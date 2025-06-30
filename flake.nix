# based on the rust template and https://scvalex.net/posts/63/
{
  inputs = {
    naersk.url = "github:nix-community/naersk/master";
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, utils, naersk }:
    utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        fonts = pkgs.fetchzip {
          url = "https://sourceforge.net/projects/dejavu/files/dejavu/2.37/dejavu-fonts-ttf-2.37.zip";
          hash = "sha256-eUV9CThmZLXMosUjvwvMwnWtZpgwFGZZws848kcOgE4=";
        };
        naersk-lib = pkgs.callPackage naersk { };
        libPath = with pkgs; lib.makeLibraryPath [
          libGL
          libxkbcommon
          wayland
          xorg.libX11
          xorg.libXcursor
          xorg.libXi
          xorg.libXrandr
        ];
      in
      {
        defaultPackage = naersk-lib.buildPackage {
          src = ./.;
          pname = "graphemy_editor";
          nativeBuildInputs = [ pkgs.makeWrapper ];
          buildInputs = with pkgs; [ xorg.libxcb fonts ];
          overrideMain = x: {
            preBuild = ''
              cp ${fonts}/ttf/DejaVuSans.ttf ./editor/fonts
              cp ${fonts}/ttf/DejaVuSansMono.ttf ./editor/fonts
            '';
          };
          postInstall = "wrapProgram \"$out/bin/graphemy_editor\" --prefix LD_LIBRARY_PATH : \"${libPath}\"";
        };
        
        packages.graphemy_cli = naersk-lib.buildPackage {
          src = ./.;
          pname = "graphemy_cli";
        };

        devShell = with pkgs; mkShell {
          buildInputs = [
            rustup
            cargo-expand
            pre-commit
            xorg.libxcb
            cloc
          ];
          RUST_SRC_PATH = rustPlatform.rustLibSrc;
          LD_LIBRARY_PATH = libPath;
        };
      }
    );
}
