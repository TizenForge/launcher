//! The launcher side of TizenForge System. The launcher only reads the Home app. The TizenForge app changes it.
use std::time::{Duration, Instant};
use tizenforge_app::{Application, Event};
use tizenforge_packages::{ApplicationManager, HomeApp};
use tizenforge_system_client::{Install, InstallRequest, Phase, Request, Response, SystemClient};

pub const SAMSUNG_HOME: &str = HomeApp::SAMSUNG;
/// An app finds TizenForge System by this key.
const SYSTEM: &str = "http://tizenforge.github.io/metadata/system";
/// The user refused the question of the service, so this is no failure.
const CANCELLED: &str = "cancelled";
const TIMEOUT: Duration = Duration::from_secs(4);
const REMOVAL_POLL: Duration = Duration::from_secs(2);
const REMOVAL_TIMEOUT: Duration = Duration::from_secs(10);

/// A text for the user about an error code of the service. The log keeps the code.
fn plain(code: &str) -> &'static str {
    match code {
        "busy" => "TizenForge System is busy. Try again later",
        "not-installed" => "The TV does not have this app",
        "remove-failed" => "The TV refused the removal",
        "denied" | "invalid" => "TizenForge System refused the request",
        "unsupported" => "Update TizenForge System for this function",
        "home" => "TizenForge System protects this app",
        "no-root" => "This needs the root helpers of TizenForge System",
        _ => "TizenForge System cannot do this now",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Home {
    Asking,
    App(String),
    Unavailable(String),
}

/// A removal that TizenForge System did not end yet.
struct Removing {
    /// The reply ID of the last request, until its answer comes.
    reply: Option<u64>,
    /// None until the first answer.
    job: Option<u64>,
    asked: Instant,
}

pub struct Service {
    /// The app until `connect` uses it.
    app: Option<Application>,
    client: Option<SystemClient>,
    pending: Vec<(u64, Request, Instant)>,
    launcher: String,
    /// The app ID of TizenForge System, when the TV has it.
    pub system: Option<String>,
    fallback: bool,
    pub home: Home,
    removing: Option<Removing>,
    /// A text for the user about the last removal.
    pub removal: Option<String>,
}

impl Service {
    pub fn new(app: &Application) -> Service {
        Service { app: Some(app.clone()), launcher: app.application_id().to_string(), ..Service::empty() }
    }

    /// Finds the service once. The package manager can be slow, so this does not run before the first frame.
    fn connect(&mut self) {
        let Some(app) = &self.app.take() else { return };
        let started = Instant::now();
        let prefix = self.launcher.strip_suffix(".launcher").unwrap_or(&self.launcher);
        let system = format!("{prefix}.system");
        // Without a System of the same prefix, the one on the TV has the Home app.
        self.system = match ApplicationManager::installed_application(&system) {
            Ok(None) => ApplicationManager::installed_applications()
                .inspect_err(|e| log::warn!("launcher: installed apps: {e}"))
                .unwrap_or_default()
                .into_iter()
                .find(|info| info.metadata.contains_key(SYSTEM))
                .map(|info| info.application_id),
            _ => Some(system),
        };
        self.client = self
            .system
            .as_ref()
            .and_then(|system| SystemClient::new(app, system).inspect_err(|e| log::warn!("launcher: system client: {e}")).ok());
        log::debug!("launcher: system client in {} ms", started.elapsed().as_millis());
    }

    pub fn empty() -> Service {
        Service {
            app: None,
            client: None,
            pending: Vec::new(),
            launcher: String::new(),
            system: None,
            fallback: false,
            home: Home::Asking,
            removing: None,
            removal: None,
        }
    }

    fn send(&mut self, request: Request) {
        let Some(client) = self.client.as_mut() else {
            self.home = Home::Unavailable(String::from("TizenForge System is not available"));
            return;
        };
        match client.send(request) {
            Ok(id) => self.pending.push((id, request, Instant::now())),
            Err(e) => {
                log::info!("launcher: system {request:?}: {e}");
                self.home = Home::Unavailable(String::from("TizenForge System is not running"));
            }
        }
    }

    /// Only TizenForge System can remove an app, and the TV can be without it.
    pub fn can_remove(&mut self) -> bool {
        self.connect();
        self.system.is_some()
    }

    /// Asks the service to remove an app. The service asks the user, and the TV then removes the package.
    /// When no request goes out, `removal` has the reason.
    pub fn remove(&mut self, package: &str) {
        self.connect();
        let request = InstallRequest::Remove { package: package.to_string() };
        match self.client.as_mut().map(|client| client.install(&request)) {
            Some(Ok(id)) => self.removing = Some(Removing { reply: Some(id), job: None, asked: Instant::now() }),
            Some(Err(e)) => {
                log::info!("launcher: system remove {package}: {e}");
                self.removal = Some(String::from("TizenForge System is not running"));
            }
            None => self.removal = Some(String::from("TizenForge System is not installed")),
        }
    }

    /// Ends an app that ignored the request to end. The launcher watches the process itself, so the answer changes nothing.
    pub fn close_app(&mut self, id: &str, process_id: u32) {
        self.connect();
        match self.client.as_mut().map(|client| client.close_app(id, process_id)) {
            Some(Ok(request)) => self.pending.push((request, Request::Close, Instant::now())),
            Some(Err(e)) => log::info!("launcher: system close {id}: {e}"),
            None => log::info!("launcher: no TizenForge System to close {id}"),
        }
    }

    /// Asks for the status and the Home app. Call it when the settings open, never before the first frame.
    pub fn refresh(&mut self) {
        self.connect();
        self.home = Home::Asking;
        self.send(Request::Status);
        self.send(Request::Home);
    }

    /// The app ID of the TizenForge app, which has the page for the Home app.
    pub fn settings_app(&self) -> Option<String> {
        self.system.as_ref().map(|system| format!("{system}.settings"))
    }

    /// Takes the answer of the service from an event. Gives true when the state changed.
    pub fn response(&mut self, event: &Event) -> bool {
        let Some(client) = &self.client else { return false };
        let (install, response) = (client.install_response(event), client.response(event));
        self.take(install, response)
    }

    /// An error has the same form for each request, so both decoders accept it and only the ID tells the request.
    fn take(&mut self, install: Option<(u64, Result<Install, String>)>, response: Option<(u64, Response)>) -> bool {
        match (install, response) {
            (Some((id, result)), _) if self.removing.as_ref().is_some_and(|r| r.reply == Some(id)) => self.removed(id, result),
            (_, Some((id, response))) => self.answer(id, response),
            _ => false,
        }
    }

    /// The first answer only starts the job, and `tick` asks for the end. A refusal of the user needs no text.
    fn removed(&mut self, id: u64, result: Result<Install, String>) -> bool {
        let Some(removing) = self.removing.take_if(|r| r.reply == Some(id)) else {
            return false;
        };
        self.removal = match result {
            Err(e) => {
                log::warn!("launcher: system remove: {e}");
                Some(format!("The app cannot be removed. {}", plain(&e)))
            }
            // Another job replaced the state, so the result is not known.
            Ok(install) if removing.job.is_some_and(|job| job != install.job) => None,
            Ok(install) if !install.phase.is_final() => {
                self.removing = Some(Removing { reply: None, job: Some(install.job), asked: Instant::now() });
                None
            }
            Ok(install) if install.phase == Phase::Failed && install.error != CANCELLED => {
                log::warn!("launcher: system remove: {} {}", install.error, install.detail);
                Some(format!("The app cannot be removed. {}", plain(&install.error)))
            }
            Ok(install) if install.phase == Phase::Done => Some(String::from("The app is removed")),
            Ok(_) => None,
        };
        self.removal.is_some()
    }

    /// Asks for the state of the removal. Gives true when the service does not answer.
    fn poll_removal(&mut self, now: Instant) -> bool {
        let Some(removing) = &mut self.removing else { return false };
        let waited = now.duration_since(removing.asked);
        if removing.reply.is_some() {
            if waited < REMOVAL_TIMEOUT {
                return false;
            }
            self.removing = None;
            self.removal = Some(String::from("TizenForge System does not answer"));
            return true;
        }
        if waited >= REMOVAL_POLL {
            removing.asked = now;
            match self.client.as_mut().map(|client| client.install(&InstallRequest::Status)) {
                Some(Ok(id)) => removing.reply = Some(id),
                Some(Err(e)) => log::info!("launcher: system remove status: {e}"),
                None => self.removing = None,
            }
        }
        false
    }

    fn answer(&mut self, id: u64, response: Response) -> bool {
        let Some(index) = self.pending.iter().position(|(p, _, _)| *p == id) else {
            return false;
        };
        let (_, request, _) = self.pending.remove(index);
        match response {
            Response::Status { home_fallback, .. } => self.fallback = home_fallback,
            Response::Home { application_id } => self.home = Home::App(application_id),
            Response::Error(e) => {
                log::warn!("launcher: system {request:?}: {e}");
                if request == Request::Home {
                    self.home = Home::Unavailable(String::from(plain(&e)));
                }
            }
            // The launcher asks for nothing else.
            _ => {}
        }
        true
    }

    /// Ends requests without an answer. Gives true when the state changed.
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let removal = self.poll_removal(now);
        let late: Vec<Request> =
            self.pending.iter().filter(|(_, _, sent)| now.duration_since(*sent) > TIMEOUT).map(|(_, r, _)| *r).collect();
        if late.is_empty() {
            return removal;
        }
        self.pending.retain(|(_, _, sent)| now.duration_since(*sent) <= TIMEOUT);
        if late.contains(&Request::Home) {
            self.home = Home::Unavailable(String::from("TizenForge System does not answer"));
        }
        true
    }

    /// Why the Home app is not known. Empty without a problem.
    pub fn problem(&self) -> &str {
        match &self.home {
            Home::Unavailable(why) => why,
            _ => "",
        }
    }

    /// The service selected Samsung Home itself, so the user must know the reason.
    pub fn fallback_notice(&self) -> &'static str {
        match &self.home {
            Home::App(id) if id == SAMSUNG_HOME && self.fallback => {
                "The Home app closed 3 times shortly after its start, so the TV uses Samsung Home. You can change this in System."
            }
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAUNCHER: &str = "io.github.tizenforge.launcher";

    fn service() -> Service {
        let pending = vec![(1, Request::Status, Instant::now()), (2, Request::Home, Instant::now())];
        Service { pending, launcher: LAUNCHER.into(), ..Service::empty() }
    }

    fn status() -> Response {
        Response::Status { version: "0.1.0".into(), uptime_seconds: 3, can_change_home: true, home_fallback: true }
    }

    #[test]
    fn a_fallback_to_samsung_home_gives_a_notice() {
        let mut s = service();
        s.answer(1, status());
        assert_eq!(s.fallback_notice(), "", "no Home answer yet");
        s.answer(2, Response::Home { application_id: SAMSUNG_HOME.into() });
        assert_ne!(s.fallback_notice(), "");
        s.home = Home::App(LAUNCHER.into());
        assert_eq!(s.fallback_notice(), "");
    }

    #[test]
    fn an_unknown_home_app_has_a_reason() {
        let mut s = service();
        s.answer(2, Response::Error("unavailable".into()));
        assert_eq!(s.problem(), "TizenForge System cannot do this now");
    }

    #[test]
    fn a_removal_ends_with_the_state_of_its_job() {
        let removing = |reply, job| Service { removing: Some(Removing { reply, job, asked: Instant::now() }), ..Service::empty() };

        let mut s = removing(Some(1), None);
        assert!(!s.removed(9, Err("busy".into())), "the answer to another request");
        assert!(!s.removed(1, Ok(Install::new(4, Phase::Queued))));
        assert!(!s.poll_removal(Instant::now()), "too early for the next request");
        assert_eq!(s.removing.as_ref().map(|r| (r.reply, r.job)), Some((None, Some(4))));

        let mut s = removing(Some(2), Some(4));
        assert!(s.removed(2, Ok(Install::new(4, Phase::Done))));
        assert!(s.removing.is_none());

        let failed = |error: &str| {
            let mut install = Install::new(4, Phase::Failed);
            install.fail(error, "");
            install
        };
        assert!(removing(Some(2), Some(4)).removed(2, Ok(failed("remove-failed"))));
        assert!(!removing(Some(2), Some(4)).removed(2, Ok(failed(CANCELLED))));
        assert!(!removing(Some(2), Some(4)).removed(2, Ok(Install::new(5, Phase::Done))), "another job");

        let mut s = removing(Some(2), Some(4));
        assert!(s.poll_removal(Instant::now() + REMOVAL_TIMEOUT));
        assert!(s.removing.is_none() && s.removal.is_some());
    }

    #[test]
    fn an_answer_to_another_request_changes_nothing() {
        let mut s = service();
        assert!(!s.answer(7, status()));
        assert!(!s.fallback);
    }
}
