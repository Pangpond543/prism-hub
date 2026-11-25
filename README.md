# Prism Hub

**TH** — บ้านของทุกแอปในชุด Prism: เห็นทุกแอปในหน้าเดียว เปิด ติดตั้ง อัปเดตทั้งชุดในคลิกเดียว ซ่อมไฟล์ที่หาย
ถอนการติดตั้ง (ลงถังขยะเสมอ) ดูพื้นที่ดิสก์ สถิติการใช้ ตรวจสุขภาพเครื่อง ตั้งเปิดพร้อม Windows สำรองการตั้งค่าเป็นไฟล์เดียว
และมีกล่องค้นหาด่วน (Ctrl+Alt+P) เปิดแอปหรือคำสั่งของแอปได้จากทุกที่ อยู่ในถาดข้างนาฬิกา แจ้งเตือนเมื่อมีเวอร์ชันใหม่

**EN** — The home of every Prism app: see them all on one page, open, install, update the whole suite in one click, repair
missing files, uninstall (always to the Recycle Bin), check disk use and usage stats, run a health check, choose what
starts with Windows, back up settings to one file, and open any app or app action from a quick launcher (Ctrl+Alt+P).
Lives in the tray and tells you when a new version is out.

คู่มือแบบชี้แล้วรู้ / Point-and-learn guide: https://pangpond543.github.io/prism/hub.html

## ดาวน์โหลด / Download

ไปที่หน้า **[Releases](../../releases/latest)** แล้วเลือกไฟล์ใดไฟล์หนึ่ง (Windows 10/11, 64-bit) /
Go to the **[Releases page](../../releases/latest)** and pick one:

| ไฟล์ / File | ใช้เมื่อ / For |
| --- | --- |
| `Prism-Hub-x.y.z-Setup.exe` | **แนะนำ** — ตัวติดตั้ง มีไอคอนบนเดสก์ท็อปและเมนู Start · **Recommended** — installer with desktop & Start-menu shortcuts |
| `Prism-Hub-x.y.z-Portable.zip` | ไม่ต้องติดตั้ง — แตกไฟล์ zip แล้วดับเบิลคลิก `prism-hub.exe` · No install — unzip and run `prism-hub.exe` |

> **Windows เตือน "ไม่ทราบผู้เผยแพร่" / SmartScreen warning** — โปรแกรมยังไม่ได้ลงลายเซ็นดิจิทัล กด **ข้อมูลเพิ่มเติม → เรียกใช้อยู่ดี**
> The app is not code-signed. Click **More info → Run anyway**.

ต้องมี WebView2 (มีอยู่แล้วใน Windows 11) · Needs WebView2 (built into Windows 11).
อัปเดต: Hub อัปเดตตัวเองได้จากปุ่ม ⓘ · Updates: press ⓘ (Info) → **Check for updates**.

## ข้อมูลส่วนตัว / Privacy
สถิติการใช้เก็บในเครื่องนี้เท่านั้น Hub ติดต่อแค่ GitHub (ดูเวอร์ชันล่าสุดและโหลดไฟล์) ·
Usage statistics stay on this PC. Hub only talks to GitHub (to see new versions and download them).

## Build from source
Tauri 2 + Rust (GNU toolchain + WinLibs MinGW). `bash tools/build.sh` (exe → `app/bin`),
`bash ../tools/release/tauri-release.sh prism-hub "Prism Hub" prism-hub PrismHubBuild apps.json` from the Prism folder
(Setup.exe + Portable.zip; needs NSIS 3). The app list lives in `app/apps.json`.

## License
MIT — © 2026 Thanakorn Damrikitjaroen. Made with Claude AI.
