{
  description = "TizenForge Launcher: open apps, watch live TV and switch between HDMI inputs";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    loader = {
      url = "git+https://github.com/TizenForge/loader.git";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    platform = {
      url = "git+https://github.com/TizenForge/platform.git";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.loader.follows = "loader";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      loader,
      platform,
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (pkgs) lib;
      fonts = pkgs.runCommand "launcher-fonts" { } ''
        install -Dm444 -t $out ${pkgs.lexend}/share/fonts/truetype/lexend/deca/LexendDeca-{Light,Regular,SemiBold}.ttf
      '';
    in
    {
      lib = {
        package =
          { prefix }:
          let
            packageId = "${prefix}.launcher";
          in
          loader.lib.nativeApp {
            crate = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./rustfmt.toml
                ./build.rs
                ./src
                ./ui
              ];
            };
            inherit platform;
            id = "launcher";
            name = "Launcher";
            # Samsung Home makes the tile as wide as this picture. The launcher finds the square icon beside it.
            icon = ./banner.png;
            inherit packageId;
            # Home starts at boot before the WiFi connects, and AMD shows a network error for an app that uses the network.
            metadata."http://samsung.com/tv/metadata/use.network" = "false";
            privileges = [
              "appmanager.launch"
              "internet"
              "appmanager.kill.bgapp"
              # The list of apps follows the installs and removals of packages.
              "packagemanager.info"
            ];
            extraFiles = [
              {
                source = fonts;
                target = "res/app/fonts";
              }
              {
                source = ./icon.png;
                target = "shared/res/launcher-icon.png";
              }
            ];
            repository = "https://github.com/TizenForge/launcher";
            licenses."LexendDeca-OFL.txt" = "${pkgs.lexend.src}/OFL.txt";
          };
      };
      packages.${system} = rec {
        default = self.lib.package { prefix = "io.github.tizenforge"; };
        inherit (default) debug;
      };
      checks.${system} = self.packages.${system}.default.checks;
      apps.${system} = self.packages.${system}.default.apps // {
        preview-pack = (self.lib.package { prefix = "org.tfpreview"; }).apps.pack;
      };
      devShells.${system}.default = loader.devShells.${system}.default;
      formatter.${system} = pkgs.nixfmt;
    };
}
