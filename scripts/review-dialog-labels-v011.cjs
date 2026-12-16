// Review weekday abbreviations in all active catalogs and technical dialog labels.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'..');
const days={
en:'Sun Mon Tue Wed Thu Fri Sat',ar:'أحد اثن ثلا أرب خمي جمع سبت',bs:'Ned Pon Uto Sri Čet Pet Sub','nl-BE':'zo ma di wo do vr za',bg:'Нед Пон Вто Сря Чет Пет Съб','zh-CN':'日 一 二 三 四 五 六','zh-TW':'日 一 二 三 四 五 六',cs:'Ne Po Út St Čt Pá So',de:'So Mo Di Mi Do Fr Sa',da:'søn man tir ons tor fre lør',es:'dom lun mar mié jue vie sáb',et:'P E T K N R L',fi:'su ma ti ke to pe la',fr:'dim lun mar mer jeu ven sam',ka:'კვ ორ სამ ოთხ ხუთ პარ შაბ',el:'Κυρ Δευ Τρι Τετ Πεμ Παρ Σαβ',hi:'रवि सोम मंगल बुध गुरु शुक्र शनि',hu:'V H K Sze Cs P Szo',id:'Min Sen Sel Rab Kam Jum Sab',it:'dom lun mar mer gio ven sab',ja:'日 月 火 水 木 金 土',ko:'일 월 화 수 목 금 토',mn:'Ня Да Мя Лх Пү Ба Бя',ms:'Ahd Isn Sel Rab Kha Jum Sab',nl:'zo ma di wo do vr za',nb:'søn man tir ons tor fre lør',pl:'Nd Pn Wt Śr Cz Pt So',pt:'Dom Seg Ter Qua Qui Sex Sáb','pt-BR':'Dom Seg Ter Qua Qui Sex Sáb',ro:'Dum Lun Mar Mie Joi Vin Sâm',ru:'Вс Пн Вт Ср Чт Пт Сб',sk:'Ne Po Ut St Št Pi So',sr:'Ned Pon Uto Sre Čet Pet Sub',sv:'sön mån tis ons tor fre lör',th:'อา. จ. อ. พ. พฤ. ศ. ส.',tr:'Paz Pzt Sal Çar Per Cum Cmt',vi:'CN T2 T3 T4 T5 T6 T7'};
const common={
'zh-CN': ['FluxoDM 0.1.1 - BT / 磁力链接','磁力链接或 .torrent 文件的绝对路径：','应用','开始选中项','向上移动','向下移动','保存设置','主队列','同步队列','服务器可能允许较少的连接。续传将使用已保存的分段。'],
'zh-TW': ['FluxoDM 0.1.1 - BT / 磁力連結','磁力連結或 .torrent 檔案的絕對路徑：','套用','開始選取項目','上移','下移','儲存設定','主佇列','同步佇列','伺服器可能允許較少的連線。續傳將使用已儲存的分段。'],
ja:['FluxoDM 0.1.1 - Torrent / Magnet','Magnet リンクまたは .torrent ファイルの絶対パス：','適用','選択項目を開始','上へ','下へ','設定を保存','メイン','同期','サーバーによっては接続数が制限されます。再開時は保存済みのセグメントを使用します。'],
ko:['FluxoDM 0.1.1 - 토렌트 / 마그넷','마그넷 링크 또는 .torrent 파일의 절대 경로:','적용','선택 항목 시작','위로','아래로','설정 저장','기본','동기화','서버가 연결 수를 제한할 수 있습니다. 재개 시 저장된 세그먼트를 사용합니다.'],
hi:['FluxoDM 0.1.1 - टॉरेंट / मैग्नेट','मैग्नेट लिंक या .torrent फ़ाइल का पूर्ण पथ:','लागू करें','चयनित शुरू करें','ऊपर','नीचे','सेटिंग सहेजें','मुख्य','सिंक','सर्वर कम कनेक्शन की अनुमति दे सकता है। डाउनलोड फिर शुरू करने पर सहेजे गए खंडों का उपयोग होगा।'],
th:['FluxoDM 0.1.1 - ทอร์เรนต์ / แมกเน็ต','ลิงก์แมกเน็ตหรือพาธเต็มของไฟล์ .torrent:','นำไปใช้','เริ่มที่เลือก','ขึ้น','ลง','บันทึก','หลัก','ซิงค์','เซิร์ฟเวอร์อาจจำกัดจำนวนการเชื่อมต่อ การดาวน์โหลดต่อจะใช้ส่วนที่บันทึกไว้แล้ว'],
ka:['FluxoDM 0.1.1 - Torrent / Magnet','Magnet ბმული ან .torrent ფაილის სრული გზა:','გამოყენება','არჩეულის გაშვება','ზემოთ','ქვემოთ','შენახვა','მთავარი','სინქრონიზაცია','სერვერმა შეიძლება ნაკლები კავშირი დაუშვას. გაგრძელებისას გამოიყენება უკვე შენახული სეგმენტები.'],
ru:['FluxoDM 0.1.1 - Торрент / Magnet','Magnet-ссылка или полный путь к файлу .torrent:','Применить','Запустить выбранные','Вверх','Вниз','Сохранить','Основная','Синхронизация','Сервер может ограничить число соединений. При возобновлении используются сохранённые сегменты.'],
bg:['FluxoDM 0.1.1 - Торент / Magnet','Magnet връзка или пълен път до .torrent файл:','Приложи','Стартирай избраните','Нагоре','Надолу','Запази','Основна','Синхронизация','Сървърът може да ограничи връзките. При подновяване се използват запазените сегменти.'],
mn:['FluxoDM 0.1.1 - Торрент / Magnet','Magnet холбоос эсвэл .torrent файлын бүтэн зам:','Хэрэглэх','Сонгосныг эхлүүлэх','Дээш','Доош','Хадгалах','Үндсэн','Синхрончлол','Сервер холболтын тоог хязгаарлаж болно. Үргэлжлүүлэхэд хадгалсан хэсгүүдийг ашиглана.'],
ar:['FluxoDM 0.1.1 - تورنت / Magnet','رابط Magnet أو المسار الكامل لملف ‎.torrent‎:','تطبيق','بدء المحدد','أعلى','أسفل','حفظ الإعدادات','الرئيسية','المزامنة','قد يحد الخادم من عدد الاتصالات. يستخدم الاستئناف الأجزاء المحفوظة.']};
const keys=['FluxoDM 0.1.1 - Torrent / Magnet','Link magnet ou caminho absoluto de um arquivo .torrent:','Aplicar','Iniciar selecionados','Subir','Descer','Salvar ajustes','main_queue_name','sync_queue_name','O servidor pode permitir menos conexões. Retomadas usam os segmentos já salvos.'];
const extra={
ar:{magnet:'Magnet',torrents:'تورنت',add:'إضافة',start:'بدء',stop:'إيقاف',delete:'حذف',delete_completed:'حذف…',stop_all:'إيقاف الكل',start_queue:'بدء الطابور',stop_queue:'إيقاف الطابور',schedule:'جدولة',transfer_rate:'سرعة النقل',sort_rate:'سرعة النقل',help:'مساعدة',view:'عرض',downloads:'التنزيلات',support_toolbar:'دعم',size:'الحجم',last_attempt:'آخر محاولة','Configurações avançadas de downloads HTTP/HTTPS':'إعدادات تنزيل HTTP/HTTPS المتقدمة','Conexões por arquivo (novos downloads):':'اتصالات لكل ملف (تنزيلات جديدة):','Conexões HTTP:':'اتصالات HTTP:'},
'zh-TW':{'Nova pasta de destino (uma por tarefa):':'新的目的資料夾（每個工作一個）：','BitTorrent envia partes enquanto baixa; ao concluir, o envio e parado.':'BitTorrent 下載時會同時上傳分段；下載完成後停止上傳。','Informe a origem e clique em Ler metadados. Downloads existentes continuam em paralelo.':'輸入來源並按下「讀取中繼資料」。現有下載仍會同時進行。','Ler metadados':'讀取中繼資料'},
'zh-CN':{'BitTorrent envia partes enquanto baixa; ao concluir, o envio e parado.':'BitTorrent 在下载时同时上传分段；下载完成后停止上传。','Informe a origem e clique em Ler metadados. Downloads existentes continuam em paralelo.':'输入来源并点击“读取元数据”。现有下载仍会同时进行。'},
ka:{'Simultâneos (fila)':'ერთდროული (რიგი)'},
hi:{'Configurações avançadas de downloads HTTP/HTTPS':'उन्नत HTTP/HTTPS डाउनलोड सेटिंग'},
ko:{'Filas de downloads':'다운로드 대기열','Simultâneos (fila)':'동시 다운로드'},
el:{transfer_rate:'Ταχύτητα μεταφοράς',sort_rate:'Ταχύτητα μεταφοράς'},
vi:{video:'Video',compressed:'Tệp nén',start_queue:'Chạy hàng đợi',stop_queue:'Dừng hàng đợi'}
};
for(const [code,abbrev] of Object.entries(days)){
 const file=path.join(root,'locales',code+'.json'),cat=JSON.parse(fs.readFileSync(file,'utf8'));
 const values=abbrev.split(' ');if(values.length!==7)throw Error(code+' days');
 const delta=Object.fromEntries(['Dom','Seg','Ter','Qua','Qui','Sex','Sáb'].map((k,i)=>[k,values[i]]));
 if(common[code])Object.assign(delta,Object.fromEntries(keys.map((k,i)=>[k,common[code][i]])));
 if(extra[code])Object.assign(delta,extra[code]);
 let n=0;for(const [k,v] of Object.entries(delta)){if(!(k in cat)){console.log('Skipped missing key '+code+': '+k);continue;}if(cat[k]!==v){cat[k]=v;n++;}}
 fs.writeFileSync(file,JSON.stringify(cat,null,2)+'\n','utf8');
 console.log(code+': '+n+' changes');
}
