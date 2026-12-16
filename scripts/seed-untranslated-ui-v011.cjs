// Provisional core UI terminology in languages whose catalogs were cloned from English.
// Only replaces entries identical to English; existing Work translations are preserved.
// These are drafts, not native-reviewed language packs.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'..','locales');
const en=JSON.parse(fs.readFileSync(path.join(root,'en.json'),'utf8'));
const keys=[
 'tasks','file','downloads','view','help','add','start','stop','delete',
 'options','language','theme','categories','all_downloads','queue','filename',
 'size','progress','remaining','schedule','completed','incomplete','receiving'
];
const rows={
 ka:['ამოცანები','ფაილი','ჩამოტვირთვები','ხედი','დახმარება','დამატება','დაწყება','შეჩერება','წაშლა','პარამეტრები','ენა','თემა','კატეგორიები','ყველა ჩამოტვირთვა','რიგი','ფაილის სახელი','ზომა','პროგრესი','დარჩენილი დრო','განრიგი','დასრულებული','დაუსრულებელი','მიღება...'],
 el:['Εργασίες','Αρχείο','Λήψεις','Προβολή','Βοήθεια','Προσθήκη','Έναρξη','Διακοπή','Διαγραφή','Επιλογές','Γλώσσα','Θέμα','Κατηγορίες','Όλες οι λήψεις','Ουρά','Όνομα αρχείου','Μέγεθος','Πρόοδος','Χρόνος που απομένει','Προγραμματισμός','Ολοκληρωμένα','Μη ολοκληρωμένα','Λήψη...'],
 hi:['कार्य','फ़ाइल','डाउनलोड','दृश्य','सहायता','जोड़ें','शुरू करें','रोकें','हटाएँ','विकल्प','भाषा','थीम','श्रेणियाँ','सभी डाउनलोड','कतार','फ़ाइल का नाम','आकार','प्रगति','शेष समय','शेड्यूल','पूर्ण','अपूर्ण','प्राप्त हो रहा है...'],
 hu:['Feladatok','Fájl','Letöltések','Nézet','Súgó','Hozzáadás','Indítás','Leállítás','Törlés','Beállítások','Nyelv','Téma','Kategóriák','Összes letöltés','Várólista','Fájlnév','Méret','Folyamat','Hátralévő idő','Ütemezés','Befejezett','Befejezetlen','Fogadás...'],
 id:['Tugas','Berkas','Unduhan','Tampilan','Bantuan','Tambah','Mulai','Hentikan','Hapus','Opsi','Bahasa','Tema','Kategori','Semua unduhan','Antrean','Nama berkas','Ukuran','Kemajuan','Sisa waktu','Jadwal','Selesai','Belum selesai','Menerima...'],
 it:['Attività','File','Download','Visualizza','Aiuto','Aggiungi','Avvia','Ferma','Elimina','Opzioni','Lingua','Tema','Categorie','Tutti i download','Coda','Nome file','Dimensione','Avanzamento','Tempo rimanente','Pianifica','Completati','Incompleti','Ricezione...'],
 he:['משימות','קובץ','הורדות','תצוגה','עזרה','הוסף','התחל','עצור','מחק','אפשרויות','שפה','ערכת נושא','קטגוריות','כל ההורדות','תור','שם קובץ','גודל','התקדמות','זמן נותר','תזמון','הושלמו','לא הושלמו','מתקבל...'],
 ja:['タスク','ファイル','ダウンロード','表示','ヘルプ','追加','開始','停止','削除','オプション','言語','テーマ','カテゴリ','すべてのダウンロード','キュー','ファイル名','サイズ','進行状況','残り時間','スケジュール','完了','未完了','受信中...'],
 ko:['작업','파일','다운로드','보기','도움말','추가','시작','중지','삭제','옵션','언어','테마','카테고리','모든 다운로드','대기열','파일 이름','크기','진행률','남은 시간','예약','완료','미완료','수신 중...'],
 mn:['Даалгавар','Файл','Таталтууд','Харах','Тусламж','Нэмэх','Эхлүүлэх','Зогсоох','Устгах','Сонголтууд','Хэл','Сэдэв','Ангиллууд','Бүх таталт','Дараалал','Файлын нэр','Хэмжээ','Явц','Үлдсэн хугацаа','Хуваарь','Дууссан','Дуусаагүй','Хүлээн авч байна...'],
 ms:['Tugas','Fail','Muat Turun','Paparan','Bantuan','Tambah','Mula','Henti','Padam','Pilihan','Bahasa','Tema','Kategori','Semua Muat Turun','Baris Gilir','Nama Fail','Saiz','Kemajuan','Baki Masa','Jadual','Selesai','Belum Selesai','Menerima...'],
 nl:['Taken','Bestand','Downloads','Beeld','Help','Toevoegen','Starten','Stoppen','Verwijderen','Opties','Taal','Thema','Categorieën','Alle downloads','Wachtrij','Bestandsnaam','Grootte','Voortgang','Resterende tijd','Planning','Voltooid','Onvoltooid','Ontvangen...'],
 nb:['Oppgaver','Fil','Nedlastinger','Vis','Hjelp','Legg til','Start','Stopp','Slett','Alternativer','Språk','Tema','Kategorier','Alle nedlastinger','Kø','Filnavn','Størrelse','Fremdrift','Tid igjen','Planlegg','Fullført','Ufullstendig','Mottar...'],
 pl:['Zadania','Plik','Pobieranie','Widok','Pomoc','Dodaj','Uruchom','Zatrzymaj','Usuń','Opcje','Język','Motyw','Kategorie','Wszystkie pobrania','Kolejka','Nazwa pliku','Rozmiar','Postęp','Pozostały czas','Harmonogram','Ukończone','Nieukończone','Odbieranie...'],
 ro:['Sarcini','Fișier','Descărcări','Vizualizare','Ajutor','Adaugă','Pornește','Oprește','Șterge','Opțiuni','Limbă','Temă','Categorii','Toate descărcările','Coadă','Nume fișier','Dimensiune','Progres','Timp rămas','Programare','Finalizate','Nefinalizate','Se primește...'],
 ru:['Задачи','Файл','Загрузки','Вид','Справка','Добавить','Начать','Остановить','Удалить','Параметры','Язык','Тема','Категории','Все загрузки','Очередь','Имя файла','Размер','Прогресс','Оставшееся время','Расписание','Завершённые','Незавершённые','Получение...'],
 sk:['Úlohy','Súbor','Sťahovania','Zobraziť','Pomocník','Pridať','Spustiť','Zastaviť','Odstrániť','Možnosti','Jazyk','Motív','Kategórie','Všetky sťahovania','Front','Názov súboru','Veľkosť','Priebeh','Zostávajúci čas','Plánovanie','Dokončené','Nedokončené','Prijíma sa...'],
 sr:['Zadaci','Datoteka','Preuzimanja','Prikaz','Pomoć','Dodaj','Pokreni','Zaustavi','Obriši','Opcije','Jezik','Tema','Kategorije','Sva preuzimanja','Red','Ime datoteke','Veličina','Napredak','Preostalo vreme','Raspored','Završeno','Nedovršeno','Prijem...'],
 sv:['Uppgifter','Fil','Nedladdningar','Visa','Hjälp','Lägg till','Starta','Stoppa','Ta bort','Alternativ','Språk','Tema','Kategorier','Alla nedladdningar','Kö','Filnamn','Storlek','Förlopp','Återstående tid','Schemalägg','Slutförda','Ofullständiga','Tar emot...'],
 th:['งาน','ไฟล์','ดาวน์โหลด','มุมมอง','ช่วยเหลือ','เพิ่ม','เริ่ม','หยุด','ลบ','ตัวเลือก','ภาษา','ธีม','หมวดหมู่','ดาวน์โหลดทั้งหมด','คิว','ชื่อไฟล์','ขนาด','ความคืบหน้า','เวลาที่เหลือ','กำหนดเวลา','เสร็จสมบูรณ์','ไม่สมบูรณ์','กำลังรับ...'],
 tr:['Görevler','Dosya','İndirmeler','Görünüm','Yardım','Ekle','Başlat','Durdur','Sil','Seçenekler','Dil','Tema','Kategoriler','Tüm indirmeler','Kuyruk','Dosya adı','Boyut','İlerleme','Kalan süre','Zamanla','Tamamlanan','Tamamlanmamış','Alınıyor...'],
 vi:['Tác vụ','Tệp','Tải xuống','Xem','Trợ giúp','Thêm','Bắt đầu','Dừng','Xóa','Tùy chọn','Ngôn ngữ','Chủ đề','Danh mục','Tất cả tải xuống','Hàng đợi','Tên tệp','Kích thước','Tiến độ','Thời gian còn lại','Lên lịch','Hoàn tất','Chưa hoàn tất','Đang nhận...']
};
let count=0;
for(const [code,terms] of Object.entries(rows)) {
 if(terms.length!==keys.length)throw Error('Term length '+code+': '+terms.length);
 const file=path.join(root,code+'.json');
 const current=JSON.parse(fs.readFileSync(file,'utf8'));
 for(let i=0;i<keys.length;i++){
   const key=keys[i];
   if(current[key]===en[key]) {
     // Preserve Windows menu accelerator marker when a source menu has one.
     const prefix=en[key].startsWith('&')?'&':'';
     current[key]=prefix+terms[i];count++;
   }
 }
 fs.writeFileSync(file,JSON.stringify(current,null,2)+'\n','utf8');
}
console.log('Core UI translations drafted: '+count+' in '+Object.keys(rows).length+' locales');

const newDownloads={
ka:"ახალი ჩამოტვირთვის დამატება",el:"Προσθήκη νέας λήψης",hi:"नया डाउनलोड जोड़ें",
hu:"Új letöltés hozzáadása",id:"Tambahkan unduhan baru",it:"Aggiungi nuovo download",
he:"הוסף הורדה חדשה",ja:"新しいダウンロードを追加",ko:"새 다운로드 추가",
mn:"Шинэ таталт нэмэх",ms:"Tambah muat turun baharu",nl:"Nieuwe download toevoegen",
nb:"Legg til ny nedlasting",pl:"Dodaj nowe pobieranie",ro:"Adaugă o descărcare nouă",
ru:"Добавить новую загрузку",sk:"Pridať nové sťahovanie",sr:"Dodaj novo preuzimanje",
sv:"Lägg till ny nedladdning",th:"เพิ่มการดาวน์โหลดใหม่",tr:"Yeni indirme ekle",
vi:"Thêm lượt tải xuống mới"
};
const supportLabels={
ka:"მხარდაჭერა",el:"Υποστήριξη",hi:"सहयोग करें",hu:"Támogatás",
id:"Dukung",it:"Sostieni",he:"תמיכה",ja:"支援",ko:"후원",mn:"Дэмжих",
ms:"Sokong",nl:"Ondersteunen",nb:"Støtt",pl:"Wesprzyj",ro:"Susține",
ru:"Поддержать",sk:"Podporiť",sr:"Podrži",sv:"Stöd",th:"สนับสนุน",
tr:"Destekle",vi:"Ủng hộ"
};
let extended=0;
for(const code of Object.keys(rows)){
 const file=path.join(root,code+'.json');
 const loc=JSON.parse(fs.readFileSync(file,'utf8'));
 if(loc.new_download===en.new_download){loc.new_download='&'+newDownloads[code]+'\tCtrl+N';extended++;}
 for(const key of ['support_toolbar','Apoie']){
   if(loc[key]===en[key]){loc[key]=supportLabels[code];extended++;}
 }
 if(loc['Apoie o FluxoDM...']===en['Apoie o FluxoDM...']){
   loc['Apoie o FluxoDM...']=supportLabels[code]+' FluxoDM...';extended++;
 }
 fs.writeFileSync(file,JSON.stringify(loc,null,2)+'\n','utf8');
}
console.log('Additional new-download/support UI drafts: '+extended);
