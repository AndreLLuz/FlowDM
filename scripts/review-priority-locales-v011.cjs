// Targeted terminology and visual-label review, 2026-12-15.
// Preserve all other catalog entries, especially placeholders and shortcuts.
const fs=require('node:fs'), path=require('node:path');
const root=path.resolve(__dirname,'..');
const terms={
  'zh-CN': {tasks:'任务(&T)',file:'文件(&F)',downloads:'下载(&D)',view:'查看(&V)',help:'帮助(&H)',magnet:'磁力链接',torrents:'BT 下载',compressed:'压缩文件',documents:'文档',incomplete:'未完成',size:'大小',schedule:'计划任务',transfer_rate:'传输速度',sort_rate:'传输速度',delete_completed:'删除已完成…',add_torrent:'添加种子 / 磁力链接',help_torrent:'BT 和磁力链接帮助',last_attempt:'上次尝试时间',tooltip_150:'通过磁力链接或 .torrent 种子文件添加下载'},
  'zh-TW': {tasks:'工作(&T)',file:'檔案(&F)',downloads:'下載(&D)',view:'檢視(&V)',help:'說明(&H)',magnet:'磁力連結',torrents:'BT 下載',compressed:'壓縮檔',documents:'文件',incomplete:'未完成',size:'大小',schedule:'排程',transfer_rate:'傳輸速度',sort_rate:'傳輸速度',delete_completed:'刪除已完成…',add_torrent:'新增種子 / 磁力連結',help_torrent:'BT 與磁力連結說明',last_attempt:'上次嘗試時間',tooltip_150:'透過磁力連結或 .torrent 種子檔新增下載',add:'新增'},
  ja:{stop_all:'全停止',delete_completed:'完了分削除',start_queue:'キュー開始',stop_queue:'キュー停止',compressed:'圧縮ファイル',torrents:'Torrent',magnet:'Magnet',support_toolbar:'支援',transfer_rate:'転送速度',sort_rate:'転送速度',last_attempt:'最終試行日時',add_torrent:'Torrent / Magnet を追加',help_torrent:'Torrent と Magnet のヘルプ',tooltip_150:'Magnet リンクまたは .torrent ファイルからダウンロードを追加','Fila {}: {} | {} ativo(s) | limite {} | {} pendente(s)':'キュー {0}: {1} | 実行中 {2} 件 | 上限 {3} | 待機中 {4} 件'},
  ko:{magnet:'마그넷',torrents:'토렌트',compressed:'압축 파일',documents:'문서',schedule:'예약',delete_completed:'완료 항목 삭제',add_torrent:'토렌트 / 마그넷 추가',help_torrent:'토렌트 및 마그넷 도움말',tooltip_150:'마그넷 링크 또는 .torrent 파일로 다운로드 추가',last_attempt:'마지막 시도',transfer_rate:'전송 속도',sort_rate:'전송 속도'},
  hi:{magnet:'मैग्नेट',torrents:'टॉरेंट',compressed:'संपीड़ित',programs:'प्रोग्राम',video:'वीडियो',delete_completed:'पूर्ण हटाएँ',start_queue:'कतार शुरू',stop_queue:'कतार रोकें',stop_all:'सभी रोकें',schedule:'समय-सारणी',last_attempt:'पिछला प्रयास',transfer_rate:'स्थानांतरण गति',sort_rate:'स्थानांतरण गति',add_torrent:'टॉरेंट / मैग्नेट जोड़ें',help_torrent:'टॉरेंट और मैग्नेट सहायता',tooltip_150:'मैग्नेट लिंक या .torrent फ़ाइल से डाउनलोड जोड़ें'},
  th:{magnet:'แมกเน็ต',torrents:'ทอร์เรนต์',compressed:'ไฟล์บีบอัด',delete_completed:'ลบที่เสร็จ',last_attempt:'ลองล่าสุด',transfer_rate:'อัตราโอนข้อมูล',sort_rate:'อัตราโอนข้อมูล',incomplete:'ยังไม่เสร็จ',completed:'เสร็จแล้ว',add_torrent:'เพิ่มทอร์เรนต์ / แมกเน็ต',help_torrent:'วิธีใช้ทอร์เรนต์และแมกเน็ต',tooltip_150:'เพิ่มการดาวน์โหลดจากลิงก์แมกเน็ตหรือไฟล์ .torrent'},
  ka:{magnet:'Magnet',torrents:'ტორენტები',stop_all:'ყველას შეჩ.',options:'ოფციები',schedule:'განრიგი',start_queue:'რიგის გაშვ.',stop_queue:'რიგის შეჩ.',support_toolbar:'მხარდაჭერა',delete_completed:'წაშლა…',last_attempt:'ბოლო ცდა',remaining:'დარჩ. დრო',transfer_rate:'გადაცემის სიჩქ.',sort_rate:'გადაცემის სიჩქარე',add_torrent:'ტორენტის / Magnet-ის დამატება',help_torrent:'ტორენტისა და Magnet-ის დახმარება',tooltip_150:'ჩამოტვირთვის დამატება Magnet ბმულით ან .torrent ფაილით'},
  ru:{magnet:'Magnet',torrents:'Торренты',compressed:'Архивы',stop_all:'Стоп всем',delete_completed:'Удалить…',options:'Настройки',start_queue:'Пуск очереди',stop_queue:'Стоп очереди',remaining:'Осталось',transfer_rate:'Скорость передачи',sort_rate:'Скорость передачи',last_attempt:'Последняя попытка',add_torrent:'Добавить торрент / Magnet',help_torrent:'Справка по торрентам и Magnet',tooltip_150:'Добавить загрузку по magnet-ссылке или из файла .torrent'},
  bg:{magnet:'Magnet',torrents:'Торенти',compressed:'Архиви',programs:'Програми',incomplete:'Незавършени',completed:'Завършени',stop_all:'Стоп на всички',start_queue:'Пуск на опашка',stop_queue:'Стоп на опашка',delete_completed:'Изтрий…',last_attempt:'Последен опит',transfer_rate:'Скорост на трансфер',sort_rate:'Скорост на трансфер',add_torrent:'Добави торент / Magnet',help_torrent:'Помощ за торенти и Magnet',tooltip_150:'Добави изтегляне чрез Magnet връзка или .torrent файл'},
  mn:{magnet:'Magnet',torrents:'Торрент',compressed:'Архив',stop_all:'Бүгдийг зогсоо',start_queue:'Дараалал эхл.',stop_queue:'Дараалал зогс.',transfer_rate:'Дамжуулах хурд',sort_rate:'Дамжуулах хурд',last_attempt:'Сүүлийн оролдлого',delete_completed:'Устгах…',add_torrent:'Торрент / Magnet нэмэх',help_torrent:'Торрент ба Magnet тусламж',tooltip_150:'Magnet холбоос эсвэл .torrent файлаар таталт нэмэх'}
};
for(const [code,entries] of Object.entries(terms)){
  const f=path.join(root,'locales',code+'.json'),catalog=JSON.parse(fs.readFileSync(f,'utf8'));
  let changed=0;
  for(const [key,value] of Object.entries(entries)){
    if(!(key in catalog))throw Error(code+': unknown key '+key);
    if(catalog[key]!==value){catalog[key]=value;changed++;}
  }
  fs.writeFileSync(f,JSON.stringify(catalog,null,2)+'\n','utf8');
  console.log(code+': '+changed+' reviewed UI labels');
}
