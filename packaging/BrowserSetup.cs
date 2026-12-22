using System;
using System.IO;
using System.Diagnostics;
using System.Text;
using System.Drawing;
using System.Windows.Forms;
using Microsoft.Win32;
using System.Web.Script.Serialization;

class BrowserSetup : Form {
    const string Origin="chrome-extension://hoijmklneijgogldgnhekipgponlhpph/";
    const string Host="br.com.fluxodm.bridge";
    static readonly string Root=AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Manifest=Path.Combine(Root,"native-host.json");
    static readonly string Bridge=Path.Combine(Root,"fluxodm-native-host.exe");
    static readonly string Extension=Path.Combine(Root,"browser-extension");
    static readonly string[] Names={"Brave"};
    // Brave usa a chave de Native Messaging compartilhada com o Chromium/Chrome.
    static readonly string[] Paths={@"Google\Chrome"};
    static readonly string[] Pages={"brave://extensions"};
    static readonly JavaScriptSerializer Json=new JavaScriptSerializer();
    static string Key(int i){return @"Software\"+Paths[i]+@"\NativeMessagingHosts\"+Host;}
    static string Current(int i){
        using(var key=Registry.CurrentUser.OpenSubKey(Key(i)))
            return key==null ? null : Convert.ToString(key.GetValue(""));
    }
    static bool Owned(int i){return string.Equals(Current(i),Manifest,StringComparison.OrdinalIgnoreCase);}
    static void Disable(int i){
        if(!Owned(i)) return;
        using(var key=Registry.CurrentUser.OpenSubKey(Key(i),true)){
            key.DeleteValue("",false);
            if(key.ValueCount!=0 || key.SubKeyCount!=0) return;
        }
        Registry.CurrentUser.DeleteSubKey(Key(i),false);
    }
    static void Enable(int i){
        if(!File.Exists(Bridge)||!File.Exists(Path.Combine(Root,"fluxodm.exe")) ||
            !File.Exists(Path.Combine(Extension,"manifest.json"))) throw new IOException("Extraia o pacote completo do FlowDM.");
        string old=Current(i);
        if(old!=null && !Owned(i) && MessageBox.Show("Já existe uma conexão do FlowDM para "+Names[i]+". Deseja usar esta cópia no lugar da anterior?", "FlowDM",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
        string data=Json.Serialize(new {name=Host,description="FlowDM",path=Bridge,type="stdio",allowed_origins=new[]{Origin}});
        string tmp=Manifest+"."+Guid.NewGuid()+".tmp";
        try {
            File.WriteAllText(tmp,data,new UTF8Encoding(false));
            if(File.Exists(Manifest)) File.Replace(tmp,Manifest,null);
            else File.Move(tmp,Manifest);
        } finally {if(File.Exists(tmp)) File.Delete(tmp);}
        using(var key=Registry.CurrentUser.CreateSubKey(Key(i))) key.SetValue("",Manifest);
    }
    static void Check(int i){
        if(!Owned(i)) throw new IOException("Ative a integração para "+Names[i]+" nesta cópia.");
        var info=new ProcessStartInfo(Bridge,Origin){UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true};
        using(var p=Process.Start(info)){
            byte[] query=Encoding.UTF8.GetBytes(Json.Serialize(new {version=1,type="hello"}));
            using(var w=new BinaryWriter(p.StandardInput.BaseStream)){w.Write(query.Length);w.Write(query);}
            if(!p.WaitForExit(3500)){p.Kill();throw new IOException("Tempo de resposta esgotado.");}
            using(var r=new BinaryReader(p.StandardOutput.BaseStream)){
                int len=r.ReadInt32();
                if(len<1 || len>4096 || !Encoding.UTF8.GetString(r.ReadBytes(len)).Contains("\"ok\":true"))
                    throw new IOException("Falha na comunicação com o FlowDM.");
            }
        }
        MessageBox.Show("O registro e o auxiliar responderam. Para confirmar a conexão no navegador, clique em Testar conexão na extensão.","FlowDM");
    }
    static string BraveExecutable(){
        foreach(var hive in new[]{Registry.CurrentUser, Registry.LocalMachine}){
            using(var key=hive.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\App Paths\brave.exe")){
                string path=key==null?null:Convert.ToString(key.GetValue(""));
                if(!String.IsNullOrEmpty(path)&&File.Exists(path)) return path;
            }
        }
        foreach(var folder in new[]{Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86)}){
            string path=Path.Combine(folder,@"BraveSoftware\Brave-Browser\Application\brave.exe");
            if(File.Exists(path)) return path;
        }
        return null;
    }
    static void OpenExtensionPage(){
        Clipboard.SetText(Extension);
        string executable=BraveExecutable();
        if(executable==null){
            MessageBox.Show("Não encontrei o Brave. Abra brave://extensions no navegador. O caminho da extensão já foi copiado.","FlowDM");
            return;
        }
        Process.Start(executable,Pages[0]);
    }
    ComboBox browser=new ComboBox();
    Label status=new Label();
    TextBox page=new TextBox();
    void RefreshState(){
        int i=browser.SelectedIndex;
        page.Text=Pages[i];
        status.Text=Owned(i)?"Esta cópia está registrada para "+Names[i]+".":"Esta cópia ainda não está registrada para "+Names[i]+".";
    }
    void AddButton(string name,int x,int y,int width,Action<int> action){
        var button=new Button(){Text=name};
        button.SetBounds(x,y,width,34);
        button.Click+=delegate{try{action(browser.SelectedIndex);RefreshState();}catch(Exception ex){MessageBox.Show(ex.Message,"FlowDM");}};
        Controls.Add(button);
    }
    void Note(string text,int y,int height){
        var note=new Label(){Text=text};
        note.SetBounds(20,y,540,height); Controls.Add(note);
    }
    BrowserSetup(int initial, bool guided){
        Text="FlowDM | Integração com Brave";
        Font=new Font("Segoe UI",10);
        AutoScaleMode=AutoScaleMode.Dpi;
        ClientSize=new Size(580,407);
        FormBorderStyle=FormBorderStyle.FixedDialog;
        MaximizeBox=false;StartPosition=FormStartPosition.CenterScreen;
        Note("Conexão com o Brave — confira a situação abaixo.",18,28);
        browser.DropDownStyle=ComboBoxStyle.DropDownList;
        browser.Items.AddRange(Names);browser.SetBounds(20,55,145,30);
        Controls.Add(browser);
        AddButton("Ativar / atualizar",175,52,145,delegate(int i){Enable(i); if(Owned(i)) OpenExtensionPage();});
        AddButton("Desativar",330,52,105,Disable);
        AddButton("Testar auxiliar",445,52,115,Check);
        status.SetBounds(20,96,540,26);Controls.Add(status);
        Note("1. Abra a página de extensões do Brave.",136,28);
        page.ReadOnly=true;page.SetBounds(20,171,355,30);Controls.Add(page);
        AddButton("Abrir Brave",385,168,175,delegate(int i){OpenExtensionPage();});
        Note("2. Ative o Modo do desenvolvedor e clique em Carregar sem compactação. Cole o caminho copiado (Ctrl+V) e confirme a pasta.",219,52);
        AddButton("Abrir pasta",20,278,155,delegate(int i){Process.Start(Extension);});
        AddButton("Copiar caminho da pasta",188,278,224,delegate(int i){Clipboard.SetText(Extension);});
        Note("3. Pronto! Abra a extensão e clique em Testar conexão para conferir. Se já estiver instalada, basta testar a conexão.",333,65);
        browser.SelectedIndexChanged+=delegate{RefreshState();};
        browser.SelectedIndex=initial;
        if(guided && Owned(initial)) Shown+=delegate{try{OpenExtensionPage();}catch(Exception ex){MessageBox.Show(ex.Message,"FlowDM");}};
    }
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();
        try{
            if(args.Length==1 && args[0]=="--uninstall"){
                for(int i=0;i<Names.Length;i++) Disable(i);
                return 0;
            }
            int first=0;
            for(int i=0;i<Names.Length;i++) if(Array.IndexOf(args,"--"+Names[i])>=0){Enable(i);first=i;}
            Application.Run(new BrowserSetup(first, Array.IndexOf(args,"--Brave")>=0));return 0;
        }catch(Exception ex){MessageBox.Show(ex.Message,"FlowDM");return 1;}
    }
}
