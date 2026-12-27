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
}

internal static class NativeHostRegistration {
    internal const string HostName = "br.com.fluxodm.bridge";
    internal const string ExtensionOrigin = "chrome-extension://hoijmklneijgogldgnhekipgponlhpph/";
    internal const string ChromeStoreExtensionOrigin = "chrome-extension://cjiphijefhdnifffnohppmlphmahecff/";
    internal const string EdgeStoreExtensionOrigin = "chrome-extension://ekcndpjplneiebpfchciobpfkhiegfpn/";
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
