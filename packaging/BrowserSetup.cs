using System;
using System.IO;
using System.Diagnostics;
using System.Text;
using System.Drawing;
using System.Windows.Forms;
using Microsoft.Win32;

sealed class RegistryHostStore : IHostRegistrationStore {
    public string ReadDefault(string subKey) {
        using (var key = Registry.CurrentUser.OpenSubKey(subKey))
            return key == null ? null : Convert.ToString(key.GetValue(""));
    }
    public void WriteDefault(string subKey, string manifestPath) {
        using (var key = Registry.CurrentUser.CreateSubKey(subKey))
            key.SetValue("", manifestPath, RegistryValueKind.String);
    }
    public void RemoveOwnedDefault(string subKey, string expectedManifestPath) {
        using (var key = Registry.CurrentUser.OpenSubKey(subKey, true)) {
            if (key == null) return;
            string current = Convert.ToString(key.GetValue(""));
            if (!NativeHostRegistration.PathsEqual(current, expectedManifestPath))
                throw new IOException("O registro mudou para outra instalação; valor preservado: " + current);
            key.DeleteValue("", false);
            if (key.ValueCount != 0 || key.SubKeyCount != 0) return;
        }
        Registry.CurrentUser.DeleteSubKey(subKey, false);
    }
    public string ReadValue(string subKey, string valueName) {
        using (var key = Registry.CurrentUser.OpenSubKey(subKey))
            return key == null ? null : Convert.ToString(key.GetValue(valueName));
    }
    public bool RemoveOwnedValue(string subKey, string valueName, string expectedValue) {
        using (var key = Registry.CurrentUser.OpenSubKey(subKey, true)) {
            if (key == null) return false;
            string current = Convert.ToString(key.GetValue(valueName));
            if (!String.Equals(current, expectedValue, StringComparison.OrdinalIgnoreCase)) return false;
            key.DeleteValue(valueName, false);
            if (key.ValueCount != 0 || key.SubKeyCount != 0) return true;
        }
        Registry.CurrentUser.DeleteSubKey(subKey, false);
        return true;
    }
}

sealed class BrowserSetup : Form {
    static readonly BrowserTarget[] Targets = { BrowserTarget.BraveChrome, BrowserTarget.Edge, BrowserTarget.Firefox };
    static readonly string[] Pages = { "brave://extensions", "edge://extensions", "about:debugging#/runtime/this-firefox" };
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Extension = Path.Combine(Root, "browser-extension");
    static string ExtensionFor(BrowserTarget target) { return target == BrowserTarget.Firefox ? Path.Combine(Root, "browser-extension-firefox") : Extension; }
    static readonly IHostRegistrationStore Store = new RegistryHostStore();

    static bool Owned(BrowserTarget target) {
        return NativeHostRegistration.PathsEqual(
            Store.ReadDefault(NativeHostRegistration.RegistrySubKey(target)),
            NativeHostRegistration.ManifestPath(Root, target));
    }
    static void Enable(BrowserTarget target) { NativeHostRegistration.Enable(Store, target, Root); }
    static void Disable(BrowserTarget target) { NativeHostRegistration.Disable(Store, target, Root); }

    static bool StoreExtensionRegistered(BrowserTarget target) {
        foreach (string subKey in NativeHostRegistration.StoreExtensionRegistrySubKeys(target)) {
            using (var key = Registry.CurrentUser.OpenSubKey(subKey)) {
                string updateUrl = key == null ? null : Convert.ToString(key.GetValue("update_url"));
                if (String.Equals(updateUrl, NativeHostRegistration.StoreUpdateUrl(target), StringComparison.OrdinalIgnoreCase))
                    return true;
            }
        }
        return false;
    }

    static string BrowserExecutable(BrowserTarget target) {
        if (target == BrowserTarget.Firefox) return BrowserExecutableByName("firefox.exe", @"Mozilla Firefox\firefox.exe");
        string[] names = target == BrowserTarget.Edge ? new[] { "msedge.exe" } : new[] { "brave.exe", "chrome.exe" };
        foreach (string exeName in names) {
            foreach (var hive in new[] { Registry.CurrentUser, Registry.LocalMachine }) {
                using (var key = hive.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\App Paths\" + exeName)) {
                    string path = key == null ? null : Convert.ToString(key.GetValue(""));
                    if (!String.IsNullOrEmpty(path) && File.Exists(path)) return path;
                }
            }
        }
        foreach (var folder in new[] { Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86) }) {
            foreach (string relative in target == BrowserTarget.Edge
                ? new[] { @"Microsoft\Edge\Application\msedge.exe" }
                : new[] { @"BraveSoftware\Brave-Browser\Application\brave.exe", @"Google\Chrome\Application\chrome.exe" }) {
                string path = Path.Combine(folder, relative);
                if (File.Exists(path)) return path;
            }
        }
        return target == BrowserTarget.BraveChrome ? BrowserExecutableByName("opera.exe", @"Programs\Opera\launcher.exe") : null;
    }
    static string BrowserExecutableByName(string exeName, string relativePath) {
        foreach (var hive in new[] { Registry.CurrentUser, Registry.LocalMachine }) {
            using (var key = hive.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\App Paths\" + exeName)) {
                string path = key == null ? null : Convert.ToString(key.GetValue(""));
                if (!String.IsNullOrEmpty(path) && File.Exists(path)) return path;
            }
        }
        foreach (var folder in new[] { Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86) }) {
            string path = Path.Combine(folder, relativePath);
            if (File.Exists(path)) return path;
        }
        return null;
    }

    static void OfferStorePageIfMissing(string exeName, string relativePath, string userDataRoot, BrowserTarget target) {
        string executable = BrowserExecutableByName(exeName, relativePath);
        if (executable == null || NativeHostRegistration.StoreExtensionInstalled(userDataRoot, target)) return;
        Process.Start(executable, NativeHostRegistration.StorePageUrl(target));
    }

    static void OfferStorePages(BrowserTarget target) {
        string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        if (target == BrowserTarget.BraveChrome) {
            OfferStorePageIfMissing("brave.exe", @"BraveSoftware\Brave-Browser\Application\brave.exe",
                Path.Combine(local, @"BraveSoftware\Brave-Browser\User Data"), target);
            OfferStorePageIfMissing("chrome.exe", @"Google\Chrome\Application\chrome.exe",
                Path.Combine(local, @"Google\Chrome\User Data"), target);
        } else if (target == BrowserTarget.Edge) {
            OfferStorePageIfMissing("msedge.exe", @"Microsoft\Edge\Application\msedge.exe",
                Path.Combine(local, @"Microsoft\Edge\User Data"), target);
        } else if (target == BrowserTarget.Firefox) {
            string executable = BrowserExecutable(target);
            if (executable != null) Process.Start(executable, Pages[2]);
        }
        if (target == BrowserTarget.BraveChrome) {
            string opera = BrowserExecutableByName("opera.exe", @"Programs\Opera\launcher.exe");
            if (opera != null) Process.Start(opera, NativeHostRegistration.ChromeStorePageUrl);
        }
    }

    static void OpenExtensionPage(BrowserTarget target) {
        bool storeOffer = StoreExtensionRegistered(target);
        if (!storeOffer) Clipboard.SetText(ExtensionFor(target));
        string executable = BrowserExecutable(target);
        string url = storeOffer
            ? NativeHostRegistration.StorePageUrl(target)
            : Pages[Array.IndexOf(Targets, target)];
        if (target == BrowserTarget.BraveChrome && executable != null && executable.IndexOf("Opera", StringComparison.OrdinalIgnoreCase) >= 0)
            url = storeOffer ? NativeHostRegistration.ChromeStorePageUrl : "opera://extensions";
        if (executable == null) {
            MessageBox.Show(
                "Não encontrei o navegador. Abra " + url + (storeOffer ? "." : ". O caminho da extensão foi copiado."),
                "FlowDM");
            return;
        }
        Process.Start(executable, url);
    }

    ComboBox browser = new ComboBox();
    Label status = new Label();
    Label firstGuide;
    Label secondGuide;
    TextBox page = new TextBox();
    BrowserTarget SelectedTarget() { return Targets[Math.Max(0, browser.SelectedIndex)]; }
    void RefreshState() {
        BrowserTarget target = SelectedTarget();
        bool storeOffer = StoreExtensionRegistered(target);
        page.Text = storeOffer
            ? NativeHostRegistration.StorePageUrl(target)
            : Pages[Array.IndexOf(Targets, target)];
        status.Text = Owned(target)
            ? "Esta cópia está registrada para " + NativeHostRegistration.TargetName(target) +
                (storeOffer ? "; a extensão oficial foi oferecida pela loja." : ".")
            : "Esta cópia ainda não está registrada para " + NativeHostRegistration.TargetName(target) + ".";
        if (firstGuide != null)
            firstGuide.Text = storeOffer
                ? "Confirme a ativação da extensão oficial no navegador."
                : "Abra a página de extensões e ative o Modo do desenvolvedor.";
        if (secondGuide != null)
            secondGuide.Text = storeOffer
                ? "A loja correta para este navegador foi aberta."
                : "Clique em Carregar sem compactação e selecione a pasta browser-extension copiada.";
        if (target == BrowserTarget.Firefox) {
            firstGuide.Text = "Abra about:debugging e escolha Este Firefox.";
            secondGuide.Text = "Carregue temporariamente o manifest.json da pasta Firefox. Repita após reiniciar o navegador.";
        }
    }
    void AddButton(string name, int x, int y, int width, Action<BrowserTarget> action) {
        var button = new Button { Text = name };
        button.SetBounds(x, y, width, 34);
        button.Click += delegate { try { action(SelectedTarget()); RefreshState(); }
            catch (Exception ex) { MessageBox.Show(ex.Message, "FlowDM"); } };
        Controls.Add(button);
    }
    Label Note(string text, int y, int height) {
        var note = new Label { Text = text };
        note.SetBounds(20, y, 540, height);
        Controls.Add(note);
        return note;
    }

    BrowserSetup(int initial, bool guided) {
        Text = "FlowDM — gerenciador de downloads";
        Font = new Font("Segoe UI", 10);
        AutoScaleMode = AutoScaleMode.Dpi;
        ClientSize = new Size(580, 420);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        Note("Brave, Chrome e Opera compartilham esta integração.", 18, 28);
        Note("Edge e Firefox usam registros independentes.", 44, 28);
        browser.DropDownStyle = ComboBoxStyle.DropDownList;
        browser.Items.AddRange(new object[] { NativeHostRegistration.TargetName(BrowserTarget.BraveChrome),
            NativeHostRegistration.TargetName(BrowserTarget.Edge), NativeHostRegistration.TargetName(BrowserTarget.Firefox) });
        browser.SetBounds(20, 78, 280, 30);
        Controls.Add(browser);
        AddButton("Ativar / atualizar", 20, 120, 145, delegate(BrowserTarget target) { Enable(target); if (Owned(target)) OpenExtensionPage(target); });
        AddButton("Desativar", 175, 120, 105, Disable);
        AddButton("Testar auxiliar", 290, 120, 145, delegate(BrowserTarget target) {
            if (!Owned(target)) throw new IOException("Ative a integração para " + NativeHostRegistration.TargetName(target) + " nesta cópia.");
            string arguments = target == BrowserTarget.Firefox
                ? "\"" + NativeHostRegistration.ManifestPath(Root, target) + "\" " + NativeHostRegistration.FirefoxExtensionId
                : NativeHostRegistration.ExtensionOrigin;
            var info = new ProcessStartInfo(NativeHostRegistration.HostPath(Root), arguments) {
                UseShellExecute = false, CreateNoWindow = true, RedirectStandardInput = true, RedirectStandardOutput = true
            };
            using (var process = Process.Start(info)) {
                byte[] query = Encoding.UTF8.GetBytes("{\"version\":1,\"type\":\"hello\"}");
                using (var writer = new BinaryWriter(process.StandardInput.BaseStream)) { writer.Write(query.Length); writer.Write(query); }
                if (!process.WaitForExit(3500)) { process.Kill(); throw new IOException("Tempo de resposta esgotado."); }
                using (var reader = new BinaryReader(process.StandardOutput.BaseStream)) {
                    int length = reader.ReadInt32();
                    if (length < 1 || length > 4096 || !Encoding.UTF8.GetString(reader.ReadBytes(length)).Contains("\"ok\":true"))
                        throw new IOException("Falha na comunicação com o FlowDM.");
                }
            }
            MessageBox.Show("O registro e o auxiliar responderam. Para confirmar a conexão no navegador, clique em Testar conexão na extensão.", "FlowDM");
        });
        status.SetBounds(20, 164, 540, 26);
        Controls.Add(status);
        firstGuide = Note("Abra a página de extensões e ative o Modo do desenvolvedor.", 202, 28);
        page.ReadOnly = true;
        page.SetBounds(20, 235, 355, 30);
        Controls.Add(page);
        AddButton("Abrir navegador", 385, 232, 175, OpenExtensionPage);
        secondGuide = Note("Clique em Carregar sem compactação e selecione a pasta browser-extension copiada.", 278, 34);
        AddButton("Abrir pasta", 20, 326, 155, delegate(BrowserTarget target) { Process.Start(ExtensionFor(target)); });
        AddButton("Copiar caminho da pasta", 188, 326, 224, delegate(BrowserTarget target) { Clipboard.SetText(ExtensionFor(target)); });
        Note("Depois, abra a extensão e clique em Testar conexão.", 374, 28);
        browser.SelectedIndexChanged += delegate { RefreshState(); };
        browser.SelectedIndex = initial;
        if (guided && Owned(SelectedTarget()))
            Shown += delegate { try { OpenExtensionPage(SelectedTarget()); } catch (Exception ex) { MessageBox.Show(ex.Message, "FlowDM"); } };
    }

    static bool HasArg(string[] args, string value) { return Array.IndexOf(args, value) >= 0; }
    [STAThread]
    static int Main(string[] args) {
        Application.EnableVisualStyles();
        try {
            if (HasArg(args, "--installer-sync")) {
                NativeHostRegistration.ApplyInstallerSetupCommand(Store, Root, args);
                if (HasArg(args, "--BraveChrome")) OfferStorePages(BrowserTarget.BraveChrome);
                if (HasArg(args, "--Edge")) OfferStorePages(BrowserTarget.Edge);
                if (HasArg(args, "--Firefox")) OfferStorePages(BrowserTarget.Firefox);
                return 0;
            }
            if (HasArg(args, "--set-registration")) {
                NativeHostRegistration.ApplyRegistrationCommand(Store, Root, args);
                return 0;
            }
            if (HasArg(args, "--refresh-registration")) {
                NativeHostRegistration.ApplyRefreshRegistrationCommand(Store, Root, args);
                return 0;
            }
            if (HasArg(args, "--uninstall")) {
                NativeHostRegistration.UninstallOwnedRegistrations(Store, Root);
                return 0;
            }
            bool shared = false;
            bool edge = false;
            bool firefox = false;
            foreach (string argument in args) {
                BrowserTarget target;
                if (!NativeHostRegistration.TryParseTargetArgument(argument, out target)) continue;
                if (target == BrowserTarget.BraveChrome) shared = true;
                if (target == BrowserTarget.Edge) edge = true;
                if (target == BrowserTarget.Firefox) firefox = true;
            }
            bool sharedReady = false;
            bool edgeReady = false;
            bool firefoxReady = false;
            var errors = new StringBuilder();
            if (shared) {
                try { Enable(BrowserTarget.BraveChrome); sharedReady = true; }
                catch (Exception ex) { errors.AppendLine(ex.Message); }
            }
            if (edge) {
                try { Enable(BrowserTarget.Edge); edgeReady = true; }
                catch (Exception ex) { errors.AppendLine(ex.Message); }
            }
            if (firefox) {
                try { Enable(BrowserTarget.Firefox); firefoxReady = true; }
                catch (Exception ex) { errors.AppendLine(ex.Message); }
            }
            if (errors.Length != 0) MessageBox.Show(errors.ToString(), "FlowDM");
            int initial = sharedReady ? 0 : edgeReady ? 1 : firefoxReady ? 2 : 0;
            if (sharedReady || edgeReady || firefoxReady || (!shared && !edge && !firefox))
                Application.Run(new BrowserSetup(initial, sharedReady || edgeReady || firefoxReady));
            return errors.Length == 0 ? 0 : 1;
        } catch (Exception ex) {
            if (HasArg(args, "--installer-sync")) {
                MessageBox.Show("A integração da extensão não foi concluída. " + ex.Message, "FlowDM");
            } else if (HasArg(args, "--set-registration") || HasArg(args, "--refresh-registration") || HasArg(args, "--uninstall")) {
                Console.Error.WriteLine(ex.Message);
            } else {
                MessageBox.Show(ex.Message, "FlowDM");
            }
            return 1;
        }
    }
}
