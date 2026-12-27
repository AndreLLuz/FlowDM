using System;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;

internal enum BrowserTarget {
    BraveChrome,
    Edge
}

internal interface IHostRegistrationStore {
    string ReadDefault(string subKey);
    void WriteDefault(string subKey, string manifestPath);
    void RemoveOwnedDefault(string subKey, string expectedManifestPath);
    string ReadValue(string subKey, string valueName);
    void WriteValue(string subKey, string valueName, string value);
    bool RemoveOwnedValue(string subKey, string valueName, string expectedValue);
}

internal static class NativeHostRegistration {
    internal const string HostName = "br.com.fluxodm.bridge";
    internal const string ExtensionOrigin = "chrome-extension://hoijmklneijgogldgnhekipgponlhpph/";
    internal const string ChromeStoreExtensionId = "cjiphijefhdnifffnohppmlphmahecff";
    internal const string EdgeStoreExtensionId = "ekcndpjplneiebpfchciobpfkhiegfpn";
    internal const string ChromeStoreExtensionOrigin = "chrome-extension://" + ChromeStoreExtensionId + "/";
    internal const string EdgeStoreExtensionOrigin = "chrome-extension://" + EdgeStoreExtensionId + "/";
    internal const string ChromeStoreUpdateUrl = "https://clients2.google.com/service/update2/crx";
    internal const string EdgeStoreUpdateUrl = "https://edge.microsoft.com/extensionwebstorebase/v1/crx";
    internal const string ChromeStorePageUrl = "https://chromewebstore.google.com/detail/" + ChromeStoreExtensionId;
    internal const string EdgeStorePageUrl = "https://microsoftedge.microsoft.com/addons/detail/" + EdgeStoreExtensionId;
    internal static readonly string[] ExtensionOrigins = {
        ExtensionOrigin,
        ChromeStoreExtensionOrigin,
        EdgeStoreExtensionOrigin
    };

    internal static string RegistrySubKey(BrowserTarget target) {
        if (target == BrowserTarget.BraveChrome)
            return @"Software\Google\Chrome\NativeMessagingHosts\" + HostName;
        if (target == BrowserTarget.Edge)
            return @"Software\Microsoft\Edge\NativeMessagingHosts\" + HostName;
        throw new ArgumentOutOfRangeException("target");
    }

    internal static string[] StoreExtensionRegistrySubKeys(BrowserTarget target) {
        if (target == BrowserTarget.BraveChrome)
            return new[] {
                @"Software\Google\Chrome\Extensions\" + ChromeStoreExtensionId,
                @"Software\BraveSoftware\Brave-Browser\Extensions\" + ChromeStoreExtensionId
            };
        if (target == BrowserTarget.Edge)
            return new[] {
                @"Software\Microsoft\Edge\Extensions\" + EdgeStoreExtensionId
            };
        throw new ArgumentOutOfRangeException("target");
    }

    internal static string StoreUpdateUrl(BrowserTarget target) {
        if (target == BrowserTarget.BraveChrome) return ChromeStoreUpdateUrl;
        if (target == BrowserTarget.Edge) return EdgeStoreUpdateUrl;
        throw new ArgumentOutOfRangeException("target");
    }

    internal static string StorePageUrl(BrowserTarget target) {
        if (target == BrowserTarget.BraveChrome) return ChromeStorePageUrl;
        if (target == BrowserTarget.Edge) return EdgeStorePageUrl;
        throw new ArgumentOutOfRangeException("target");
    }

    static string OwnershipFile(string root) {
        return Path.Combine(Path.GetFullPath(root), "store-extension-registration.txt");
    }

    static string[] ReadOwnedStoreKeys(string root) {
        string path = OwnershipFile(root);
        if (!File.Exists(path)) return new string[0];
        var keys = new System.Collections.Generic.List<string>();
        foreach (string line in File.ReadAllLines(path, Encoding.UTF8)) {
            string value = line.Trim();
            bool known = false;
            foreach (BrowserTarget target in new[] { BrowserTarget.BraveChrome, BrowserTarget.Edge })
                foreach (string allowed in StoreExtensionRegistrySubKeys(target))
                    if (String.Equals(value, allowed, StringComparison.OrdinalIgnoreCase)) known = true;
            if (known && !keys.Contains(value)) keys.Add(value);
        }
        return keys.ToArray();
    }

    static void WriteOwnedStoreKeys(string root, System.Collections.Generic.IEnumerable<string> keys) {
        string path = OwnershipFile(root);
        string temp = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try {
            File.WriteAllLines(temp, new System.Collections.Generic.List<string>(keys).ToArray(), new UTF8Encoding(false));
            if (File.Exists(path)) File.Replace(temp, path, null);
            else File.Move(temp, path);
        } finally {
            if (File.Exists(temp)) File.Delete(temp);
        }
    }

    static void RegisterStoreExtension(IHostRegistrationStore store, BrowserTarget target, string root) {
        string expected = StoreUpdateUrl(target);
        string[] subKeys = StoreExtensionRegistrySubKeys(target);
        foreach (string subKey in subKeys) {
            string current = store.ReadValue(subKey, "update_url");
            if (!String.IsNullOrWhiteSpace(current) && !String.Equals(current, expected, StringComparison.OrdinalIgnoreCase))
                throw new IOException(TargetName(target) + " já tem outra origem de extensão registrada; registro preservado: " + current);
        }
        var owned = new System.Collections.Generic.List<string>(ReadOwnedStoreKeys(root));
        foreach (string subKey in subKeys) {
            string current = store.ReadValue(subKey, "update_url");
            if (String.IsNullOrWhiteSpace(current)) {
                store.WriteValue(subKey, "update_url", expected);
                if (!owned.Contains(subKey)) owned.Add(subKey);
                WriteOwnedStoreKeys(root, owned);
            }
        }
        WriteOwnedStoreKeys(root, owned);
    }

    static void RemoveStoreExtension(IHostRegistrationStore store, BrowserTarget target, string root) {
        string expected = StoreUpdateUrl(target);
        var owned = new System.Collections.Generic.List<string>(ReadOwnedStoreKeys(root));
        foreach (string subKey in StoreExtensionRegistrySubKeys(target)) {
            if (!owned.Contains(subKey)) continue;
            store.RemoveOwnedValue(subKey, "update_url", expected);
            owned.Remove(subKey);
        }
        WriteOwnedStoreKeys(root, owned);
    }

    internal static void ApplyInstallerSetupCommand(IHostRegistrationStore store, string root, string[] args) {
        if (args.Length < 1 || args[0] != "--installer-sync")
            throw new ArgumentException("Comando do instalador inválido.");
        bool shared = false;
        bool edge = false;
        for (int i = 1; i < args.Length; i++) {
            BrowserTarget target;
            if (!TryParseTargetArgument(args[i], out target))
                throw new ArgumentException("Navegador não reconhecido no instalador: " + args[i]);
            if (target == BrowserTarget.BraveChrome) {
                if (shared) throw new ArgumentException("Navegador compartilhado repetido no instalador.");
                shared = true;
            } else {
                if (edge) throw new ArgumentException("Edge repetido no instalador.");
                edge = true;
            }
        }
        ValidateInstallerTarget(store, BrowserTarget.BraveChrome, root, shared);
        ValidateInstallerTarget(store, BrowserTarget.Edge, root, edge);
        SyncInstallerTarget(store, BrowserTarget.BraveChrome, root, shared);
        SyncInstallerTarget(store, BrowserTarget.Edge, root, edge);
    }

    static void ValidateInstallerTarget(IHostRegistrationStore store, BrowserTarget target, string root, bool selected) {
        if (!selected) return;
        string existingHost = store.ReadDefault(RegistrySubKey(target));
        string manifest = ManifestPath(root);
        if (!String.IsNullOrWhiteSpace(existingHost) && !PathsEqual(existingHost, manifest))
            throw new IOException(TargetName(target) + " já aponta para outra instalação do host; registro preservado: " + existingHost);
        string expected = StoreUpdateUrl(target);
        foreach (string subKey in StoreExtensionRegistrySubKeys(target)) {
            string current = store.ReadValue(subKey, "update_url");
            if (!String.IsNullOrWhiteSpace(current) && !String.Equals(current, expected, StringComparison.OrdinalIgnoreCase))
                throw new IOException(TargetName(target) + " já tem outra origem de extensão registrada; registro preservado: " + current);
        }
    }

    static void SyncInstallerTarget(IHostRegistrationStore store, BrowserTarget target, string root, bool selected) {
        if (selected) {
            Enable(store, target, root);
            RegisterStoreExtension(store, target, root);
        } else {
            try { Disable(store, target, root); } catch (IOException) { }
            RemoveStoreExtension(store, target, root);
        }
    }

    internal static void UninstallOwnedRegistrations(IHostRegistrationStore store, string root) {
        foreach (BrowserTarget target in new[] { BrowserTarget.BraveChrome, BrowserTarget.Edge }) {
            try { Disable(store, target, root); } catch (IOException) { }
            RemoveStoreExtension(store, target, root);
        }
        string ownershipFile = OwnershipFile(root);
        if (File.Exists(ownershipFile)) File.Delete(ownershipFile);
    }

    internal static bool TryParseTargetArgument(string argument, out BrowserTarget target) {
        if (String.Equals(argument, "--Brave", StringComparison.OrdinalIgnoreCase) ||
            String.Equals(argument, "--Chrome", StringComparison.OrdinalIgnoreCase) ||
            String.Equals(argument, "--BraveChrome", StringComparison.OrdinalIgnoreCase)) {
            target = BrowserTarget.BraveChrome;
            return true;
        }
        if (String.Equals(argument, "--Edge", StringComparison.OrdinalIgnoreCase)) {
            target = BrowserTarget.Edge;
            return true;
        }
        target = BrowserTarget.BraveChrome;
        return false;
    }

    internal static void ApplyRegistrationCommand(IHostRegistrationStore store, string root, string[] args) {
        BrowserTarget target;
        if (args.Length != 3 || args[0] != "--set-registration" ||
            (args[1] != "--enable" && args[1] != "--disable") ||
            !TryParseTargetArgument(args[2], out target))
            throw new ArgumentException("Comando de integração inválido.");
        if (args[1] == "--enable") Enable(store, target, root);
        else Disable(store, target, root);
    }

    internal static void ApplyRefreshRegistrationCommand(IHostRegistrationStore store, string root, string[] args) {
        BrowserTarget target;
        if (args.Length != 2 || args[0] != "--refresh-registration" ||
            !TryParseTargetArgument(args[1], out target))
            throw new ArgumentException("Comando de atualização da integração inválido.");
        RefreshRegistration(store, target, root);
    }

    internal static string TargetName(BrowserTarget target) {
        if (target == BrowserTarget.BraveChrome) return "Brave e Chrome (integração compartilhada)";
        if (target == BrowserTarget.Edge) return "Edge";
        throw new ArgumentOutOfRangeException("target");
    }

    internal static string ManifestPath(string root) {
        return Path.GetFullPath(Path.Combine(root, "native-host.json"));
    }

    internal static string HostPath(string root) {
        return Path.GetFullPath(Path.Combine(root, "fluxodm-native-host.exe"));
    }

    internal static bool PathsEqual(string left, string right) {
        if (String.IsNullOrWhiteSpace(left) || String.IsNullOrWhiteSpace(right)) return false;
        try {
            return String.Equals(Path.GetFullPath(left.Trim()), Path.GetFullPath(right.Trim()), StringComparison.OrdinalIgnoreCase);
        } catch {
            return String.Equals(left.Trim(), right.Trim(), StringComparison.OrdinalIgnoreCase);
        }
    }

    internal static string BuildManifest(string root) {
        var manifest = new {
            name = HostName,
            description = "FlowDM Native Messaging host",
            path = HostPath(root),
            type = "stdio",
            allowed_origins = ExtensionOrigins
        };
        return new JavaScriptSerializer().Serialize(manifest);
    }

    internal static void Enable(IHostRegistrationStore store, BrowserTarget target, string root) {
        Register(store, target, root, false);
    }

    // Explicitly invoked by the user's "Reiniciar" action. Unlike checkbox
    // activation, this may replace a stale path so the current installation
    // becomes the registered host.
    internal static void RefreshRegistration(IHostRegistrationStore store, BrowserTarget target, string root) {
        Register(store, target, root, true);
    }

    static void Register(IHostRegistrationStore store, BrowserTarget target, string root, bool replaceExisting) {
        if (store == null) throw new ArgumentNullException("store");
        string manifest = ManifestPath(root);
        string key = RegistrySubKey(target);
        string existing = store.ReadDefault(key);
        if (!replaceExisting && !String.IsNullOrWhiteSpace(existing) && !PathsEqual(existing, manifest))
            throw new IOException(TargetName(target) + " já aponta para outra instalação do host: " + existing);

        string bridge = HostPath(root);
        if (!File.Exists(bridge) || !File.Exists(Path.Combine(root, "fluxodm.exe")) ||
            !File.Exists(Path.Combine(root, "browser-extension", "manifest.json")))
            throw new IOException("Extraia o pacote completo do FlowDM.");

        string temp = manifest + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try {
            File.WriteAllText(temp, BuildManifest(root), new UTF8Encoding(false));
            if (File.Exists(manifest)) File.Replace(temp, manifest, null);
            else File.Move(temp, manifest);
        } finally {
            if (File.Exists(temp)) File.Delete(temp);
        }
        store.WriteDefault(key, manifest);
    }

    internal static bool Disable(IHostRegistrationStore store, BrowserTarget target, string root) {
        if (store == null) throw new ArgumentNullException("store");
        string key = RegistrySubKey(target);
        string existing = store.ReadDefault(key);
        if (String.IsNullOrWhiteSpace(existing)) return false;
        string manifest = ManifestPath(root);
        if (!PathsEqual(existing, manifest))
            throw new IOException(TargetName(target) + " aponta para outra instalação; registro preservado: " + existing);
        store.RemoveOwnedDefault(key, manifest);
        return true;
    }
}
