## Prism Hub 1.0.1 — fixes

### ภาษาไทย

รุ่นแก้บั๊ก — ทำให้ Prism Hub ไม่ค้างหรือพังเมื่อเจอไฟล์เสีย ดิสก์เต็ม หรือเน็ตมีปัญหา

- ถ้าไฟล์ตั้งค่าของ Hub เสีย (เช่น ปิดเครื่องกะทันหัน) Hub ใช้ค่าเริ่มต้นแทน — ก่อนหน้านี้การตรวจอัปเดตอัตโนมัติอาจหยุดทำงานไปเลย
- ถ้าไฟล์สถิติการใช้งานเสีย Hub เริ่มนับใหม่ (เก็บไฟล์เดิมไว้เป็น usage.broken.json) แทนที่หน้าสถิติจะใช้ไม่ได้
- ดิสก์เต็ม: ตรวจที่ว่างก่อนโหลด แล้วบอกตรงๆ ว่า "ที่ในดิสก์ไม่พอ" (เดิมขึ้นว่าเชื่อมต่อเน็ตไม่ได้)
- ถ้าการติดตั้ง / อัปเดตเกิดข้อผิดพลาดกลางทาง แอปนั้นไม่ค้างสถานะ "กำลังทำงาน" ตลอดไปอีกแล้ว
- กดติดตั้ง / อัปเดตซ้ำเร็วๆ จะไม่เริ่มงานซ้อนกันสองงาน
- แก้การตรวจเวอร์ชันหลายแอปพร้อมกันที่บางครั้งปนข้อมูลกัน (ทำให้ถาม GitHub เกินจำเป็น)

**วิธีอัปเดต** — กด "อัปเดต" ใน Prism Hub (หน้า ⓘ) หรือโหลด `Prism-Hub-1.0.1-Setup.exe` / `Prism-Hub-1.0.1-Portable.zip`

---

### English

A bug-fix release — Prism Hub no longer stalls or breaks on damaged files, a full disk or network trouble.

- A damaged settings file (e.g. after a sudden power-off) now falls back to defaults — before, the automatic update check could stop for good.
- A damaged usage-statistics file starts fresh (the old one is kept as usage.broken.json) instead of breaking the Statistics page.
- Full disk: free space is checked before a download and the message says "not enough disk space" (it used to say the internet was down).
- An install / update that fails half-way no longer leaves the app stuck as "busy".
- Clicking install / update twice quickly no longer starts two jobs.
- Fixed side-by-side version checks that could mix up their data (and use more GitHub requests than needed).

**How to update** — press "Update" in Prism Hub (ⓘ page), or download `Prism-Hub-1.0.1-Setup.exe` / `Prism-Hub-1.0.1-Portable.zip`.
