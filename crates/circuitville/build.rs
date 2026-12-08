// The assets (parts, projects, quest levels, docs) are embedded into the binary: rebuild when any of them change.
//
// For Windows targets this also embeds the exe resources: the icon (Explorer, taskbar, Alt+Tab), version information
// (the file's Properties > Details tab) and an application manifest declaring per-monitor DPI awareness, UTF-8 as the
// process code page, long-path support and the modern common-controls look for native message boxes.

#[allow(dead_code)]
mod icon_art {
    include!("src/icon_art.rs");
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="Circuitville.Circuitville" version="1.0.0.0"/>
  <description>Circuitville: Raspberry Pi circuit simulator</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=../../assets");
    println!("cargo:rerun-if-changed=src/icon_art.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources();
    }
}

fn windows_resources() {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let ico = out.join("circuitville.ico");
    if let Err(e) = std::fs::write(&ico, icon_art::icon_ico()) {
        println!("cargo:warning=could not write the icon: {e}");
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().unwrap_or("circuitville.ico"));
    res.set("ProductName", "Circuitville");
    res.set("FileDescription", "Circuitville - Raspberry Pi circuit simulator");
    res.set("CompanyName", "Circuitville contributors");
    res.set("LegalCopyright", "Apache-2.0 (code), CC-BY (docs and artwork)");
    res.set("OriginalFilename", "circuitville.exe");
    res.set("InternalName", "circuitville");
    res.set_manifest(MANIFEST);
    // A missing resource compiler (rc.exe / windres) must not break the build: the exe just has no embedded icon.
    if let Err(e) = res.compile() {
        println!("cargo:warning=Windows resources were not embedded ({e}); install the Windows SDK or mingw windres to get the exe icon");
    }
}
