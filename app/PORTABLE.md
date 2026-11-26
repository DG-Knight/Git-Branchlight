# Branchlight — Windows x64 Portable Preview

แตก ZIP ไปยังโฟลเดอร์ที่เขียนไฟล์ได้ แล้วดับเบิลคลิก Branchlight.exe โดยไม่ต้องติดตั้ง ไม่แก้ Registry และไม่เพิ่ม PATH
รุ่นแรกสำหรับ Windows 10/11 แบบ 64 บิต ต้องมีไดรเวอร์กราฟิกที่รองรับ OpenGL สำหรับหน้าจอ ส่วนคำสั่ง CMD ไม่ใช้หน้าจอหรือ OpenGL
รุ่นนี้รวม C runtime ไว้ในโปรแกรม ฟังก์ชัน Git actions ใช้ Git for Windows บนเครื่อง และการลงชื่อเข้าใช้ GitHub ใช้ Git Credential Manager

## ใช้งานหน้าจอ
- File > Add local repository… หรือ Ctrl+O: เปิดคลังเดิม
- File > New repository… หรือ Ctrl+N: สร้างคลัง
- Current repository / Ctrl+T: เลือกคลังที่เคยเพิ่มไว้
- Changes / History หรือ Ctrl+1 / Ctrl+2: ดูไฟล์และประวัติ
- Repository > Show in Explorer: เปิดโฟลเดอร์งาน
- Repository > Open in Command Prompt: เปิด CMD ที่โฟลเดอร์คลัง
- File > Options…: ตั้งชื่อ อีเมล โปรแกรมแก้ไขไฟล์ (.exe) เทอร์มินัล และธีม รวมทั้งการแจ้งผลในแอป การเปิดคลังล่าสุดเมื่อเริ่มโปรแกรม และการลดภาพเคลื่อนไหว กด Save เพื่อบันทึก
- รายการคลังบันทึกอัตโนมัติที่ %LOCALAPPDATA%\Branchlight\branchlight-settings.txt และเปิดคลังล่าสุดเมื่อเริ่มโปรแกรม; อ่านค่ารุ่นเก่าข้างโปรแกรมเมื่อยังไม่มีไฟล์กลาง ใช้ --settings <พาธไฟล์> หากต้องการเก็บค่าพกพาแยก
- Stage working file: เตรียมไฟล์ที่เปิดดู; Commit to <branch>: บันทึกทุกไฟล์ที่ staged โดยค่าเริ่มต้นจะถามยืนยันก่อน สามารถตั้งค่าได้ใน Options > Prompts
- Branch > New branch…: สร้างและสลับสาขาเมื่อไม่มีงานค้าง
- F5: อ่านข้อมูลคลังใหม่

## ใช้จาก CMD โดยไม่เปิดหน้าจอ
เปิด CMD ในโฟลเดอร์ที่แตก ZIP แล้วใช้:

    branchlight-cli.exe --help
    branchlight-cli.exe init "C:\My Project"
    branchlight-cli.exe status "C:\My Project"
    branchlight-cli.exe log "C:\My Project"

เปิดหน้าจอพร้อมคลังที่เลือก:

    Branchlight.exe --repo "C:\My Project"

CLI รุ่นนี้มี init/status/log/clone/fetch ไม่ใช่คำสั่ง Git ครบชุด
เมนู Open in Command Prompt เปิด CMD ของ Windows; หากต้องใช้คำสั่ง git ของเดิม เครื่องต้องมี Git อยู่แล้ว ซึ่งแอปไม่ได้ติดตั้งหรือพ่วงให้
คำสั่งที่ผิดหรือเปิดคลังไม่ได้คืนรหัส 1; สำเร็จคืนรหัส 0

## ขอบเขตรุ่นทดลอง
เปิด Git actions ที่แถบด้านบนเพื่อใช้ Sync, Branches, Stashes และ Conflicts
ยังไม่ใช่โปรแกรมทดแทน GitHub Desktop ครบถ้วน และยังไม่ยืนยันความลื่นบนเครื่องแรมรวม 512 MB หรือ Windows รุ่นเก่า/32 บิต
หน้าจอและข้อความอ้างอิงจาก GitHub Desktop; ใช้ชื่อ Branchlight และไม่ใช้โลโก้ GitHub
ใช้ egui/eframe, gitoxide และ arboard ตามสิทธิ์ MIT/Apache-2.0; รายการเวอร์ชันอยู่ใน Cargo.lock

## เพิ่มเติมรุ่นแผงคลังและ HTTPS
- Current repository เปิดแผงด้านซ้าย มี Filter และเมนู Add; รายการบันทึกอัตโนมัติ
- สำหรับคลังส่วนตัว HTTPS เลือก File > Options > Accounts > Sign in with GitHub แล้วใช้ Clone repository หรือ Fetch origin
- CMD: branchlight-cli clone <https-url> <new-folder> และ branchlight-cli fetch <repository>
- Current branch ค้นหาและสลับสาขาได้เมื่อไม่มีงานค้าง รองรับไฟล์ปกติที่ไม่ใช้ filters/autocrlf/worktrees ข้อมูลเดิมรวมใหม่ไม่เกิน 64 MiB
- Sync แสดงจำนวนคอมมิตที่รอส่งและรับ Pull ใช้ fast-forward หากสาขาแยกจากกัน เลือก Merge หรือ Rebase ในแท็บ Branches
- Stashes เก็บไฟล์ที่แก้และไฟล์ใหม่ Apply เรียกงานกลับและเก็บสำเนา stash ไว้
- เมื่อเกิด conflict เลือกเวอร์ชันไฟล์ หรือใช้ Edit here และ Save and stage resolution สำหรับไฟล์ข้อความ UTF-8 ขนาดไม่เกิน 256 KiB หากใช้ editor ภายนอกให้กด Stage edited file กด Continue operation เมื่อจัดการครบ

## กราฟสาขาและประวัติไฟล์

- เปิด View > Commit graph หรือกด Ctrl+K แล้วค้นหา Commit graph กราฟอ่านข้อมูลเมื่อเปิดหน้าจอ แสดงได้สูงสุด 300 commit จาก HEAD สาขาในเครื่อง สาขาติดตาม remote และ tag โดยใช้ข้อมูลที่มีอยู่บนเครื่อง
- คลิกข้อความ commit เพื่อดูรายชื่อไฟล์และ diff ค้นหาด้วยชื่อ branch, tag, SHA, ผู้เขียน หรือข้อความ commit ได้ เมื่อค้นหา โปรแกรมแสดงผลเป็นรายการเพื่อป้องกันการลากเส้นข้าม commit ที่ถูกกรองออก
- เปรียบเทียบสองจุดโดยคลิก commit ต้นทาง กด Compare from this commit แล้วคลิกข้อความ commit ปลายทาง รายการไฟล์และ diff อ่านจากต้นทางไปปลายทาง กด Cancel comparison เพื่อกลับสู่การดูรายละเอียด commit เดียว
- เปิด File history จากหัวข้อไฟล์ใน Changes หรือในรายละเอียด commit โปรแกรมแสดงการเปลี่ยนแปลงที่พาธนั้นเทียบกับ parent แรกภายในช่วงที่โหลด การเปลี่ยนชื่อไฟล์ต้องค้นหาพาธเดิมแยกต่างหาก
- Ctrl+K เปิด Command palette พิมพ์คำค้น ใช้ลูกศรเลือกคำสั่ง กด Enter เพื่อเรียกใช้หรือ Esc เพื่อปิด

- History > Select branch to compare, Branch > Compare to branch, or Ctrl+K > Compare to branch opens the branch picker. Select a local or fetched remote-tracking branch to see the file changes from its tip to the current HEAD.
- View > Worktrees list shows the main and linked working directories. Select a path to open its Changes and History views.
