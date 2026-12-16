// "Resume" means continue an interrupted transfer, never a CV or summary.
const fs=require('node:fs'),path=require('node:path'),root=path.resolve(__dirname,'..');
const words={en:'Resume',ar:'استئناف',bs:'Nastavi','nl-BE':'Hervatten',bg:'Възобнови','zh-CN':'继续下载','zh-TW':'繼續下載',cs:'Pokračovat',de:'Fortsetzen',da:'Fortsæt',es:'Reanudar',et:'Jätka',fi:'Jatka',fr:'Reprendre',ka:'გაგრძელება',el:'Συνέχεια',hi:'फिर शुरू करें',hu:'Folytatás',id:'Lanjutkan',it:'Riprendi',ja:'再開',ko:'재개',mn:'Үргэлжлүүлэх',ms:'Sambung',nl:'Hervatten',nb:'Fortsett',pl:'Wznów',pt:'Continuar','pt-BR':'Continuar',ro:'Reia',ru:'Возобновить',sk:'Pokračovať',sr:'Nastavi',sv:'Fortsätt',th:'ดาวน์โหลดต่อ',tr:'Devam et',vi:'Tiếp tục'};
for(const [code,word] of Object.entries(words)){
 const file=path.join(root,'locales',code+'.json'),cat=JSON.parse(fs.readFileSync(file,'utf8'));
 if(cat['Continuar']!==word){cat['Continuar']=word;fs.writeFileSync(file,JSON.stringify(cat,null,2)+'\n','utf8');console.log(code);}
}
