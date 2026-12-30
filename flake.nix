{
  description = "Kurotify — independent native Spotify client";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      pkgsFor = system: nixpkgs.legacyPackages.${system};
      version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;

      kurotifyFor = system:
        let
          pkgs = pkgsFor system;
          inherit (pkgs) lib;
          runtimeLibs = with pkgs; [
            alsa-lib
            fontconfig
            freetype
            libGL
            libX11
            libXcursor
            libXi
            libXinerama
            libXrandr
            libxkbcommon
            openssl
            vulkan-loader
            wayland
            zlib
            zstd
          ];
        in
        pkgs.rustPlatform.buildRustPackage {
          pname = "kurotify";
          inherit version;
          src = self;

          cargoLock.lockFile = ./Cargo.lock;
          cargoBuildFlags = [ "--workspace" ];
          doCheck = false;
          # The build has no repository to ask.
          env.KUROTIFY_COMMIT = self.shortRev or self.dirtyShortRev or "";

          nativeBuildInputs = with pkgs; [
            pkg-config
            makeWrapper
          ];
          buildInputs = with pkgs; [
            alsa-lib
            fontconfig
            freetype
            libGL
            libX11
            libxkbcommon
            openssl
            vulkan-loader
            wayland
            zlib
            zstd
          ];

          postInstall = ''
            install -Dm644 assets/kurotify_logo_512.png \
              $out/share/icons/hicolor/512x512/apps/io.github.kurozu.Kurotify.png
            install -Dm644 packaging/linux/io.github.kurozu.Kurotify.desktop \
              $out/share/applications/io.github.kurozu.Kurotify.desktop
            install -Dm644 packaging/linux/io.github.kurozu.Kurotify.metainfo.xml \
              $out/share/metainfo/io.github.kurozu.Kurotify.metainfo.xml

            wrapProgram $out/bin/Kurotify \
              --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs}
          '';

          meta = with lib; {
            description = "Independent native Spotify client with a Liquid Glass UI";
            homepage = "https://github.com/kurozu-z/kurotify";
            license = with licenses; [ mit cc-by-nc-sa-40 ];
            platforms = platforms.linux;
            mainProgram = "Kurotify";
          };
        };
    in
    {
      packages = forAllSystems (system:
        let kurotify = kurotifyFor system;
        in {
          default = kurotify;
          inherit kurotify;
        });

      apps = forAllSystems (system:
        let kurotify = kurotifyFor system;
        in {
          default = {
            type = "app";
            program = "${kurotify}/bin/Kurotify";
          };
        });

      devShells = forAllSystems (system:
        let
          pkgs = pkgsFor system;
          kurotify = kurotifyFor system;
        in {
          default = pkgs.mkShell {
            inputsFrom = [ kurotify ];
          };
        });

      overlays.default = final: prev: {
        kurotify = kurotifyFor final.stdenv.hostPlatform.system;
      };
    };
}
