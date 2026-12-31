{
  description = "rheo-sitemap - spine-derived views for Rheo projects: a tree(1)-style sitemap, and the shared spine walk behind it";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            nodejs
            pnpm
          ];
          # package.json pins `packageManager: pnpm@10.21.0`; without this pnpm
          # downloads that exact generic-linux binary, which NixOS cannot run.
          npm_config_manage_package_manager_versions = "false";
        };
      });
}
