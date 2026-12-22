const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub struct Now {
    pub minute: i32,
    pub time: String,
    pub date: String,
    pub unix: u64,
}

pub fn time(hour: i32, minute: i32, hours24: bool) -> String {
    if hours24 {
        format!("{hour:02}:{minute:02}")
    } else {
        let h = (hour + 11) % 12 + 1;
        format!("{h}:{minute:02} {}", if hour < 12 { "AM" } else { "PM" })
    }
}

fn local(unix: libc::time_t) -> libc::tm {
    // SAFETY: localtime_r writes only to the given tm.
    unsafe {
        let mut tm = std::mem::zeroed::<libc::tm>();
        libc::localtime_r(&unix, &mut tm);
        tm
    }
}

pub fn now(hours24: bool) -> Now {
    // SAFETY: a null pointer is valid for time.
    let unix = unsafe { libc::time(std::ptr::null_mut()) };
    let tm = local(unix);
    Now {
        minute: tm.tm_hour * 60 + tm.tm_min,
        time: time(tm.tm_hour, tm.tm_min, hours24),
        date: format!("{}, {} {}", DAYS[tm.tm_wday.clamp(0, 6) as usize], tm.tm_mday, MONTHS[tm.tm_mon.clamp(0, 11) as usize]),
        unix: unix.max(0) as u64,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_12_hour_clock_has_no_hour_zero() {
        assert_eq!(super::time(0, 5, false), "12:05 AM");
        assert_eq!(super::time(12, 0, false), "12:00 PM");
        assert_eq!(super::time(23, 59, false), "11:59 PM");
        assert_eq!(super::time(7, 3, true), "07:03");
    }
}
