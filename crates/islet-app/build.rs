fn main() {
    // Take the DLLs islet.exe is linked to from System32 only. Windows
    // looks next to the program first otherwise, and a portable copy may
    // sit in a folder where others can put files, such as Downloads.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    // That does not cover the DLLs these need themselves. Load them when
    // they are first called, after `search_system_only` covered those too.
    for dll in ["advapi32.dll", "powrprof.dll", "wlanapi.dll"] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    tauri_build::build();
}
