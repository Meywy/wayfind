{ lib
, rustPlatform
}:

rustPlatform.buildRustPackage {
  pname = "wayfind";
  version = "0.1.0";
  src = ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
  };

  meta = {
    description = "A small terminal directory picker";
    license = lib.licenses.mit;
    mainProgram = "wayfind";
  };
}
