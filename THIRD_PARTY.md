# References and licensing

No upstream source code is vendored, linked, or downloaded by the build. The project currently
uses only the Rust standard library. References were inspected at these Git revisions:

| Project | Revision | Top-level license observed | Relevance |
| --- | --- | --- | --- |
| https://github.com/darlinghq/darling | 9d3e7fc337a4533cb6337d222e682cbb32b81914 | GPL-3.0; submodules differ | Mach-O / Darwin / frameworks architecture |
| https://github.com/steelbrain/metal2vulkan | 2868a1c5a469ece9941a7c93ea940999e08739cd | GPL-2.0-or-later OR LGPL-3.0-or-later | Future Metal AIR / Vulkan adapter |
| https://github.com/tiann/iDroid | 7d733b62b19925811c5d5028833578d8026bd43b | GPL-3.0; components require individual audit | Android ARM64 guest design reference |

Repository descriptions and upstream claims are not BunBlox test results. iOS execution does
not establish macOS framework or Studio compatibility. metal2vulkan is not integrated; no
shader translation or Vulkan functionality is included here. Its inspected README requires
Rust 1.98+ and describes additional runtime/device requirements.

libadrenotools / Turnip are architectural candidates only; no source or driver binaries are
included. Audit each upstream version and transitive dependency before integration. Out-of-process
use is not an automatic exemption from license obligations. Preserve notices and provide
corresponding source / relinking material as required by the selected licenses.

Apple frameworks, system images, firmware, Roblox Studio and user credentials are not shipped.
Users must have the necessary rights for supplied binaries. No decryption, protection bypass,
authentication bypass, signature bypass or anti-cheat evasion is part of the project.

Original BunBlox code: GPL-3.0-or-later. License text: LICENSE.
