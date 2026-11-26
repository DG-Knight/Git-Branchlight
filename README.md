# Branchlight — Rust desktop preview

โปรแกรม Git แบบเนทีฟที่เขียนด้วย Rust แยกจากซอร์สอ้างอิง `desktop-development` และไม่มี Electron, WebView, HTML, CSS หรือ JavaScript ในแอปใหม่

**สถานะ: รุ่นทดลองสำหรับงานในเครื่อง ยังใช้แทน GitHub Desktop ได้ไม่ครบ และยังไม่ยืนยันการใช้งานบนเครื่องแรมรวม 512 MB**

## เปิดใช้งาน

เปิด `Branchlight.exe` ในโฟลเดอร์โปรเจกต์ได้ทันที หรือสร้างเองด้วย `cargo build --release --locked` แล้วเปิด `target/release/branchlight.exe`
เลือก File > Add local repository แล้วใส่โฟลเดอร์คลัง หรือลากโฟลเดอร์ลงหน้าต่าง
ดูไฟล์ใน Changes และประวัติใน History; เลือกไฟล์แล้วกด Stage working file ก่อนใส่ข้อความ ชื่อ และอีเมลเพื่อ Commit
ปุ่ม Commit บันทึก **ทุกไฟล์ที่ staged อยู่** รวมที่เลือกไว้ด้วยโปรแกรมอื่น แต่ไม่บันทึกการแก้ไขที่ยังไม่ได้ stage
สร้างสาขาได้จาก Branch > New branch โดยยังไม่สลับสาขา ใช้ F5 รีเฟรช และ Ctrl+O เปิดคลัง

## ความสามารถและข้อจำกัด

- เปิดและสร้างคลัง ดูสถานะ ประวัติสูงสุด 300 รายการ และเปรียบเทียบเนื้อหา HEAD/ไฟล์ปัจจุบัน
- Stage ไฟล์ทั่วไป บันทึก staged changes และสร้างชื่อสาขาที่ชี้ commit ปัจจุบัน
- ยังไม่รองรับออนไลน์/บัญชี/clone/fetch/pull/push, checkout, merge/rebase, LFS, hooks หรือ signed commits
- Stage ปฏิเสธการตั้งค่าแปลงบรรทัด/attributes, ไฟล์เกิน 16 MiB, ลิงก์และซับโมดูล แทนการบันทึกผิดรูปแบบ
- ปฏิเสธ stage/commit ใน linked worktree และ sparse index รวมทั้งคอมมิตที่มี conflict หรือ intent-to-add เพื่อไม่เขียนข้อมูลผิดรูปแบบ
- เทียบไฟล์เป็นสองคอลัมน์ ยังไม่ใช่ line diff/syntax highlighting แบบต้นฉบับ
- ใช้ Windows x64 เป็นสภาพแวดล้อมสร้างปัจจุบัน การรองรับระบบเก่าหรือ 32 บิตยังไม่ผ่านการตรวจ
- ไม่คัดลอกชื่อผลิตภัณฑ์ โลโก้ หรือรูปภาพต้นฉบับ

## โครงสร้างและการทดสอบ

ส่วน Git อยู่ใน `app/src/repository.rs` และหน้าจอ/งานเบื้องหลังอยู่ใน `app/src/main.rs` เพื่อเพิ่มฟีเจอร์แยกกันได้
รัน `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check`
ตัวเลือก `--smoke-test` ปิดหน้าต่างอัตโนมัติหลัง 20 วินาที ใช้คู่กับ `--repo <folder>` สำหรับตรวจการเปิดใช้งาน
ตัวเลือก `--capture <png>` จับภาพจากเรนเดอร์จริงและปิดตัวเอง ใช้ `--width 800` ตรวจหน้าต่างแคบได้
หลักฐานและงานที่ยังไม่เสร็จอยู่ใน `docs`

## เครดิต

เขียนแอปขึ้นใหม่โดยศึกษารูปแบบการใช้งานจาก GitHub Desktop (MIT; เครื่องหมายการค้าไม่อยู่ในสิทธิ์ซอร์ส)
ใช้ egui/eframe (MIT OR Apache-2.0), gitoxide/gix (MIT OR Apache-2.0) และไลบรารี Rust ตาม Cargo.lock
อ้างอิง: https://github.com/desktop/desktop และ https://github.com/GitoxideLabs/gitoxide

## รุ่นปรับเมนู Windows portable

ชุดแจกอยู่ใน app/dist/Branchlight-Windows-x64.zip เปิด Branchlight.exe หรือใช้ branchlight-cli.exe จาก CMD ได้ อ่าน app/PORTABLE.md สำหรับวิธีใช้และขอบเขต
สร้างซ้ำด้วย powershell -ExecutionPolicy Bypass -File app/package-portable.ps1
