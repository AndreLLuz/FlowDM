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
            !File.Exists(Path.Combine(Extension,"manifest.json"))) throw new IOException("Extraia o pacote completo do FluxoDM.");
        string old=Current(i);
        if(old!=null && !Owned(i) && MessageBox.Show("Já existe uma conexão do FluxoDM para "+Names[i]+". Deseja usar esta cópia no lugar da anterior?", "FluxoDM",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
        string data=Json.Serialize(new {name=Host,description="FluxoDM",path=Bridge,type="stdio",allowed_origins=new[]{Origin}});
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
                    throw new IOException("Falha na comunicação com o FluxoDM.");
            }
        }
        MessageBox.Show("O registro e o auxiliar responderam. Para confirmar a conexão no navegador, clique em Testar conexão na extensão.","FluxoDM");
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
        button.Click+=delegate{try{action(browser.SelectedIndex);RefreshState();}catch(Exception ex){MessageBox.Show(ex.Message,"FluxoDM");}};
        Controls.Add(button);
    }
    void Note(string text,int y,int height){
        var note=new Label(){Text=text};
        note.SetBounds(20,y,540,height); Controls.Add(note);
    }
    BrowserSetup(int initial){
        Text="FluxoDM | Integração com Brave";
        Font=new Font("Segoe UI",10);
        AutoScaleMode=AutoScaleMode.Dpi;
        ClientSize=new Size(580,407);
        FormBorderStyle=FormBorderStyle.FixedDialog;
        MaximizeBox=false;StartPosition=FormStartPosition.CenterScreen;
        Note("1. Ative a conexão com o Brave (registro Native Messaging compartilhado).",18,28);
        browser.DropDownStyle=ComboBoxStyle.DropDownList;
        browser.Items.AddRange(Names);browser.SetBounds(20,55,145,30);
        Controls.Add(browser);
        AddButton("Ativar / atualizar",175,52,145,Enable);
        AddButton("Desativar",330,52,105,Disable);
        AddButton("Testar auxiliar",445,52,115,Check);
        status.SetBounds(20,96,540,26);Controls.Add(status);
        Note("2. Copie este endereço e cole na barra do navegador.",136,28);
        page.ReadOnly=true;page.SetBounds(20,171,355,30);Controls.Add(page);
        AddButton("Copiar endereço",385,168,175,delegate(int i){Clipboard.SetText(Pages[i]);});
        Note("3. Ative o Modo do desenvolvedor e clique em Carregar sem compactação. Selecione a pasta browser-extension indicada abaixo.",219,52);
        AddButton("Abrir pasta",20,278,155,delegate(int i){Process.Start(Extension);});
        AddButton("Copiar caminho da pasta",188,278,224,delegate(int i){Clipboard.SetText(Extension);});
        Note("4. Abra a extensão do FluxoDM e clique em Testar conexão. Se mover o portátil, atualize o registro e carregue a extensão da nova pasta.",333,65);
        browser.SelectedIndexChanged+=delegate{RefreshState();};
        browser.SelectedIndex=initial;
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
            Application.Run(new BrowserSetup(first));return 0;
        }catch(Exception ex){MessageBox.Show(ex.Message,"FluxoDM");return 1;}
    }
}
