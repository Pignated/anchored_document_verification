{
  inputs = {
    nixpkgs.url = "nixpkgs";
    my-flakes = {
      url = "/home/cobbn/dev-Flakes";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };
  outputs =
    {
      self,
      nixpkgs,
      my-flakes,
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      foundryShell = my-flakes.lib.${system}.mkFoundryShell { };
      rustShell = my-flakes.lib.${system}.mkRustShell {
        extraPackages = with pkgs; [ ];
        extraBuildInputs = with pkgs; [ ];
      };
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        inputsFrom = [
          foundryShell
          rustShell
        ];
        shellHook = ''
            if [ ! -f Cargo.toml  ]; then
              read -rp "Enter Rust project name (default: $(basename "$PWD")): " app_name
              app_name="''${app_name-$(basename "$PWD")}"
              cargo init --name "$app_name"
            fi
            if [ ! -f contracts/foundry.toml ]; then
            unset FOUNDRY_CONFIG
            forge init contracts --no-git
            fi
            echo "Welcome to your foundry + rust project!"
        '';

      };
    };
}
