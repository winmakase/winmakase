//! What Windows shows about a program: whose it is, what it is and which version. A program
//! without it is a file name in Task Manager, and to a virus scanner it is nobody's.
//!
//! The linker takes both resources as one compiled file, so no resource compiler is needed.

use crate::identity::{is_release, source_commit, variable};
use std::path::Path;

const COMPANY: &str = "Winmakase";
const PRODUCT: &str = "Winmakase";

/// Narrow names of files are UTF-8, and not in the system's code page.
pub const UTF8: &str = r#"
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>"#;

/// Buttons look like Windows 95's without this.
pub const CONTROLS: &str = r#"
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>"#;

/// Call from a build script, once for each program. `bin` is cargo's name for it and `file`
/// the one it has in the kit. `needs` is one of the pieces above, or nothing.
pub fn describe(bin: &str, file: &str, what: &str, needs: &str) {
    let version = variable("CARGO_PKG_VERSION");
    let numeric = version.split_once('-').map_or(version.as_str(), |(v, _)| v);
    let mut numbers = numeric.split('.').map(|part| part.parse().unwrap_or(0));
    let numbers: [u16; 4] = std::array::from_fn(|_| numbers.next().unwrap_or(0));
    let four = numbers.map(|number| number.to_string()).join(".");
    // Else every commit would build every program anew while somebody works on it.
    let build = if is_release() {
        source_commit()
    } else {
        "dev".to_owned()
    };
    let resources = [
        entry(
            16,
            &version_info(numbers, &four, &format!("{version}+{build}"), file, what),
        ),
        entry(24, manifest(file, &four, needs).as_bytes()),
    ];
    let mut compiled = entry(0, &[]);
    resources.iter().for_each(|one| compiled.extend(one));
    let to = Path::new(&variable("OUT_DIR")).join(format!("{bin}.res"));
    std::fs::write(&to, compiled).expect("the build folder can be written to");
    println!("cargo:rustc-link-arg-bin={bin}=/MANIFEST:NO");
    println!("cargo:rustc-link-arg-bin={bin}={}", to.display());
    println!("cargo:rerun-if-changed=build.rs");
}

fn manifest(file: &str, version: &str, needs: &str) -> String {
    let name = file.trim_end_matches(".exe");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="{PRODUCT}.{name}" version="{version}" processorArchitecture="amd64"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 and 11, which share it. -->
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
    </application>
  </compatibility>{needs}
</assembly>
"#
    )
}

/// One resource with the number 1 as a compiled resource file has it. The first in the file is
/// an empty one, by which the linker knows what it is.
fn entry(kind: u16, data: &[u8]) -> Vec<u8> {
    let (name, language) = if kind == 0 { (0, 0) } else { (1, 0x409) };
    let mut all = Vec::new();
    all.extend((data.len() as u32).to_le_bytes());
    all.extend(32u32.to_le_bytes());
    // A number and not a name comes after 0xFFFF. Then its flags, language and versions.
    for word in [0xFFFF, kind, 0xFFFF, name, 0, 0, 0, language, 0, 0, 0, 0] {
        all.extend(u16::to_le_bytes(word));
    }
    all.extend(data);
    align(&mut all);
    all
}

fn align(all: &mut Vec<u8>) {
    all.resize(all.len().next_multiple_of(4), 0);
}

fn wide(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

/// A piece of the version resource: its lengths, its name, its value and what belongs to it.
/// The length of a text is told in characters.
fn piece(name: &str, value: &[u8], is_text: bool, inner: &[Vec<u8>]) -> Vec<u8> {
    let length = if is_text {
        value.len() / 2
    } else {
        value.len()
    };
    let mut all = vec![0, 0];
    all.extend((length as u16).to_le_bytes());
    all.extend(u16::from(is_text).to_le_bytes());
    all.extend(wide(name));
    align(&mut all);
    all.extend(value);
    for one in inner {
        align(&mut all);
        all.extend(one);
    }
    let length = all.len() as u16;
    all[..2].copy_from_slice(&length.to_le_bytes());
    all
}

fn version_info(
    numbers: [u16; 4],
    version: &str,
    product: &str,
    file: &str,
    what: &str,
) -> Vec<u8> {
    let [a, b, c, d] = numbers.map(u32::from);
    let (high, low) = (a << 16 | b, c << 16 | d);
    // Its mark and layout, the file's and the product's version, which flags count and none of
    // them, Windows, a program.
    let fixed = [
        0xFEEF_04BD,
        0x1_0000,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        0x4_0004,
        1,
        0,
        0,
        0,
    ];
    let fixed: Vec<u8> = fixed.into_iter().flat_map(u32::to_le_bytes).collect();
    let texts = [
        ("CompanyName", COMPANY),
        ("FileDescription", what),
        ("FileVersion", version),
        ("InternalName", file.trim_end_matches(".exe")),
        ("OriginalFilename", file),
        ("ProductName", PRODUCT),
        ("ProductVersion", product),
    ]
    .map(|(name, text)| piece(name, &wide(text), true, &[]));
    // American English in UTF-16, said twice.
    let table = piece("040904B0", &[], true, &texts);
    let language = piece("Translation", &[0x09, 0x04, 0xB0, 0x04], false, &[]);
    let inner = [
        piece("StringFileInfo", &[], true, &[table]),
        piece("VarFileInfo", &[], true, &[language]),
    ];
    piece("VS_VERSION_INFO", &fixed, false, &inner)
}
