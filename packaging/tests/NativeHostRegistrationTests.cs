using System;
using System.IO;
using System.Web.Script.Serialization;
using System.Collections.Generic;

sealed class MemoryRegistrationStore : IHostRegistrationStore {
    readonly Dictionary<string, string> values = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    readonly Dictionary<string, string> namedValues = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    public Action BeforeRemove;
    public int Writes;
    static string Named(string subKey, string name) { return subKey + "|" + name; }
    public string ReadDefault(string subKey) { string value; return values.TryGetValue(subKey, out value) ? value : null; }
    public void WriteDefault(string subKey, string manifestPath) { Writes++; values[subKey] = manifestPath; }
    public void RemoveOwnedDefault(string subKey, string expectedManifestPath) {
        if (BeforeRemove != null) BeforeRemove();
        string current = ReadDefault(subKey);
        if (!NativeHostRegistration.PathsEqual(current, expectedManifestPath))
            throw new IOException("registration changed to another installation");
        values.Remove(subKey);
    }
    public string ReadValue(string subKey, string valueName) { string value; return namedValues.TryGetValue(Named(subKey, valueName), out value) ? value : null; }
    public void WriteValue(string subKey, string valueName, string value) { namedValues[Named(subKey, valueName)] = value; }
    public bool RemoveOwnedValue(string subKey, string valueName, string expectedValue) {
        string named = Named(subKey, valueName);
        string current;
        if (!namedValues.TryGetValue(named, out current) || !String.Equals(current, expectedValue, StringComparison.OrdinalIgnoreCase)) return false;
        namedValues.Remove(named);
        return true;
    }
    public void Put(string subKey, string value) { values[subKey] = value; }
    public void PutValue(string subKey, string name, string value) { namedValues[Named(subKey, name)] = value; }
}

static class NativeHostRegistrationTests {
    static int checks;
    static void Assert(bool condition, string message) {
        checks++;
        if (!condition) throw new Exception(message);
    }
    static void Throws(Action action, string messagePart) {
        checks++;
        try { action(); }
        catch (IOException ex) {
            if (ex.Message.IndexOf(messagePart, StringComparison.OrdinalIgnoreCase) >= 0) return;
            throw new Exception("Unexpected refusal: " + ex.Message);
        }
        throw new Exception("Expected refusal containing: " + messagePart);
    }

    static int TestPackagedFirefox(string root) {
        root = Path.GetFullPath(root);
        var serializer = new JavaScriptSerializer();
        string extensionPath = Path.Combine(root, "browser-extension-firefox", "manifest.json");
        Assert(File.Exists(extensionPath), "Firefox extension missing from extracted package");
        var extension = (Dictionary<string, object>)serializer.DeserializeObject(File.ReadAllText(extensionPath));
        var browserSettings = (Dictionary<string, object>)extension["browser_specific_settings"];
        var gecko = (Dictionary<string, object>)browserSettings["gecko"];
        Assert((string)gecko["id"] == NativeHostRegistration.FirefoxExtensionId, "packaged Firefox extension ID differs from the host allowlist");

        var store = new MemoryRegistrationStore();
        string key = NativeHostRegistration.RegistrySubKey(BrowserTarget.Firefox);
        string manifestPath = NativeHostRegistration.ManifestPath(root, BrowserTarget.Firefox);
        string[] args = { "--installer-sync", "--Firefox" };
        NativeHostRegistration.ApplyInstallerSetupCommand(store, root, args);
        Assert(store.ReadDefault(key) == manifestPath, "package did not support Firefox registration on clean install");
        var manifest = (Dictionary<string, object>)serializer.DeserializeObject(File.ReadAllText(manifestPath));
        var allowed = (object[])manifest["allowed_extensions"];
        Assert(allowed.Length == 1 && (string)allowed[0] == (string)gecko["id"], "registered Firefox allowlist differs from packaged extension");
        Assert((string)manifest["path"] == NativeHostRegistration.HostPath(root) && (string)manifest["type"] == "stdio", "registered host path or protocol differs");
        NativeHostRegistration.ApplyInstallerSetupCommand(store, root, args);
        Assert(store.ReadDefault(key) == manifestPath, "package did not support refreshing its own Firefox registration");
        NativeHostRegistration.UninstallOwnedRegistrations(store, root);
        Assert(store.ReadDefault(key) == null, "package did not support removing its own Firefox registration");
        Console.WriteLine("PASS: " + checks + " packaged Firefox registration checks (clean, refresh, uninstall; memory store).");
        return 0;
    }

    static int Main(string[] args) {
        if (args.Length == 2 && args[0] == "--package-root")
            return TestPackagedFirefox(args[1]);
        string root = Path.GetFullPath(args[0]);
        if (Directory.Exists(root)) Directory.Delete(root, true);
        Directory.CreateDirectory(Path.Combine(root, "browser-extension"));
        File.WriteAllText(Path.Combine(root, "fluxodm-native-host.exe"), "host fixture");
        File.WriteAllText(Path.Combine(root, "fluxodm.exe"), "app fixture");
        File.WriteAllText(Path.Combine(root, "browser-extension", "manifest.json"), "{}");
        Directory.CreateDirectory(Path.Combine(root, "browser-extension-firefox"));
        File.WriteAllText(Path.Combine(root, "browser-extension-firefox", "manifest.json"), "{}");

        string shared = NativeHostRegistration.RegistrySubKey(BrowserTarget.BraveChrome);
        string edge = NativeHostRegistration.RegistrySubKey(BrowserTarget.Edge);
        Assert(shared == @"Software\Google\Chrome\NativeMessagingHosts\br.com.fluxodm.bridge", "shared key mapping differs");
        Assert(edge == @"Software\Microsoft\Edge\NativeMessagingHosts\br.com.fluxodm.bridge", "Edge key mapping differs");
        Assert(shared != edge, "browser targets must use distinct keys");
        BrowserTarget parsed;
        Assert(NativeHostRegistration.TryParseTargetArgument("--Brave", out parsed) && parsed == BrowserTarget.BraveChrome, "legacy --Brave argument lost compatibility");
        Assert(NativeHostRegistration.TryParseTargetArgument("--Chrome", out parsed) && parsed == BrowserTarget.BraveChrome, "Chrome argument must use shared target");
        Assert(NativeHostRegistration.TryParseTargetArgument("--BraveChrome", out parsed) && parsed == BrowserTarget.BraveChrome, "shared target argument not recognized");
        Assert(NativeHostRegistration.TryParseTargetArgument("--Edge", out parsed) && parsed == BrowserTarget.Edge, "Edge argument not recognized");

        var store = new MemoryRegistrationStore();
        NativeHostRegistration.Enable(store, BrowserTarget.BraveChrome, root);
        string manifestPath = NativeHostRegistration.ManifestPath(root);
        Assert(store.ReadDefault(shared) == manifestPath, "shared target not registered to this installation");
        Assert(store.Writes == 1, "initial install did not write one shared registration");
        NativeHostRegistration.Enable(store, BrowserTarget.BraveChrome, root);
        Assert(store.ReadDefault(shared) == manifestPath && store.Writes == 2,
            "upgrade for the same installation did not refresh its own registration");
        var manifest = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(manifestPath)) as Dictionary<string, object>;
        Assert(manifest != null, "generated manifest is not JSON object");
        Assert((string)manifest["name"] == NativeHostRegistration.HostName, "host name changed");
        Assert((string)manifest["description"] == "FlowDM Native Messaging host", "manifest description is stale or incorrect");
        Assert((string)manifest["path"] == NativeHostRegistration.HostPath(root), "manifest host path is not installation-local");
        Assert((string)manifest["type"] == "stdio", "protocol type changed");
        var origins = manifest["allowed_origins"] as object[];
        Assert(NativeHostRegistration.ExtensionOrigin == "chrome-extension://hoijmklneijgogldgnhekipgponlhpph/" &&
            NativeHostRegistration.ChromeStoreExtensionOrigin == "chrome-extension://cjiphijefhdnifffnohppmlphmahecff/" &&
            NativeHostRegistration.EdgeStoreExtensionOrigin == "chrome-extension://ekcndpjplneiebpfchciobpfkhiegfpn/",
            "exact dev, Chrome Store, and Edge Store ids must remain pinned");
        Assert(origins != null && origins.Length == NativeHostRegistration.ExtensionOrigins.Length,
            "manifest must contain every explicitly approved extension origin");
        for (int i = 0; i < NativeHostRegistration.ExtensionOrigins.Length; i++)
            Assert((string)origins[i] == NativeHostRegistration.ExtensionOrigins[i],
                "manifest extension origin differs at index " + i);
        Assert(NativeHostRegistration.StoreUpdateUrl(BrowserTarget.BraveChrome) ==
            "https://clients2.google.com/service/update2/crx" &&
            NativeHostRegistration.StoreUpdateUrl(BrowserTarget.Edge) ==
            "https://edge.microsoft.com/extensionwebstorebase/v1/crx",
            "store update URLs do not match their browsers");
        Assert(NativeHostRegistration.StorePageUrl(BrowserTarget.BraveChrome) ==
            "https://chromewebstore.google.com/detail/cjiphijefhdnifffnohppmlphmahecff" &&
            NativeHostRegistration.StorePageUrl(BrowserTarget.Edge) ==
            "https://microsoftedge.microsoft.com/addons/detail/ekcndpjplneiebpfchciobpfkhiegfpn",
            "store offer pages do not match their browsers");
        string[] sharedExtensionKeys = NativeHostRegistration.StoreExtensionRegistrySubKeys(BrowserTarget.BraveChrome);
        string[] edgeExtensionKeys = NativeHostRegistration.StoreExtensionRegistrySubKeys(BrowserTarget.Edge);
        Assert(sharedExtensionKeys.Length == 2 &&
            sharedExtensionKeys[0] == @"Software\Google\Chrome\Extensions\cjiphijefhdnifffnohppmlphmahecff" &&
            sharedExtensionKeys[1] == @"Software\BraveSoftware\Brave-Browser\Extensions\cjiphijefhdnifffnohppmlphmahecff",
            "Chrome Web Store extension keys must cover Chrome and Brave");
        Assert(edgeExtensionKeys.Length == 1 &&
            edgeExtensionKeys[0] == @"Software\Microsoft\Edge\Extensions\ekcndpjplneiebpfchciobpfkhiegfpn",
            "Edge must use the Edge Add-ons extension ID");

        Assert(NativeHostRegistration.Disable(store, BrowserTarget.BraveChrome, root), "owned registration was not removed");
        Assert(store.ReadDefault(shared) == null, "owned registration remains");
        Assert(!NativeHostRegistration.Disable(store, BrowserTarget.BraveChrome, root), "absent registration reported as removed");

        string otherInstall = Path.Combine(root, "another-install", "native-host.json");
        store.Put(shared, otherInstall);
        Throws(delegate { NativeHostRegistration.Enable(store, BrowserTarget.BraveChrome, root); }, "outra instalação");
        Assert(store.ReadDefault(shared) == otherInstall, "foreign registration was overwritten");
        Throws(delegate { NativeHostRegistration.Disable(store, BrowserTarget.BraveChrome, root); }, "preservado");
        Assert(store.ReadDefault(shared) == otherInstall, "foreign registration was removed");

        NativeHostRegistration.Enable(store, BrowserTarget.Edge, root);
        Assert(store.ReadDefault(edge) == manifestPath, "Edge target did not register independently");
        Assert(store.ReadDefault(shared) == otherInstall, "Edge registration altered shared target");
        store.Put(edge, manifestPath);
        store.BeforeRemove = delegate { store.Put(edge, otherInstall); };
        Throws(delegate { NativeHostRegistration.Disable(store, BrowserTarget.Edge, root); }, "registration changed");
        Assert(store.ReadDefault(edge) == otherInstall, "registration changed during removal was deleted");

        var commands = new MemoryRegistrationStore();
        NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--enable", "--BraveChrome" });
        Assert(commands.ReadDefault(shared) == manifestPath && commands.ReadDefault(edge) == null, "shared checkbox command changed wrong target");
        NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--enable", "--Edge" });
        NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--disable", "--Chrome" });
        Assert(commands.ReadDefault(shared) == null && commands.ReadDefault(edge) == manifestPath, "shared disable command affected Edge");
        commands.Put(shared, otherInstall);
        Throws(delegate { NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--enable", "--Brave" }); }, "outra instalação");
        Throws(delegate { NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--disable", "--Chrome" }); }, "preservado");
        Assert(commands.ReadDefault(shared) == otherInstall, "checkbox action overwrote foreign registration");
        NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--disable", "--Edge" });
        Assert(commands.ReadDefault(edge) == null && commands.ReadDefault(shared) == otherInstall, "Edge disable command affected shared target");
        bool rejected = false;
        try { NativeHostRegistration.ApplyRegistrationCommand(commands, root, new[] { "--set-registration", "--disable", "--Unknown" }); }
        catch (ArgumentException) { rejected = true; }
        Assert(rejected && commands.ReadDefault(shared) == otherInstall, "unsupported target accepted");

        var refreshCommands = new MemoryRegistrationStore();
        refreshCommands.Put(shared, otherInstall);
        refreshCommands.Put(edge, otherInstall);
        NativeHostRegistration.ApplyRefreshRegistrationCommand(refreshCommands, root,
            new[] { "--refresh-registration", "--BraveChrome" });
        Assert(refreshCommands.ReadDefault(shared) == manifestPath,
            "explicit shared refresh did not repair a stale manifest path");
        Assert(refreshCommands.ReadDefault(edge) == otherInstall,
            "shared refresh changed the unselected Edge registration");
        NativeHostRegistration.ApplyRefreshRegistrationCommand(refreshCommands, root,
            new[] { "--refresh-registration", "--Edge" });
        Assert(refreshCommands.ReadDefault(edge) == manifestPath,
            "explicit Edge refresh did not repair a stale manifest path");
        Assert(refreshCommands.ReadDefault(shared) == manifestPath,
            "Edge refresh changed the shared registration");
        bool badRefreshRejected = false;
        try {
            NativeHostRegistration.ApplyRefreshRegistrationCommand(refreshCommands, root,
                new[] { "--refresh-registration", "--Unknown" });
        } catch (ArgumentException) { badRefreshRejected = true; }
        Assert(badRefreshRejected && refreshCommands.ReadDefault(shared) == manifestPath &&
            refreshCommands.ReadDefault(edge) == manifestPath,
            "refresh accepted an unsupported target or altered registrations");

        string firefox = NativeHostRegistration.RegistrySubKey(BrowserTarget.Firefox);
        Assert(firefox == @"Software\Mozilla\NativeMessagingHosts\br.com.fluxodm.bridge", "Firefox registry key");
        Assert(NativeHostRegistration.TryParseTargetArgument("--Opera", out parsed) && parsed == BrowserTarget.BraveChrome, "Opera shared registration");
        NativeHostRegistration.Enable(refreshCommands, BrowserTarget.Firefox, root);
        string firefoxManifest = NativeHostRegistration.ManifestPath(root, BrowserTarget.Firefox);
        Assert(refreshCommands.ReadDefault(firefox) == firefoxManifest, "Firefox host not registered");
        var firefoxJson = new JavaScriptSerializer().DeserializeObject(File.ReadAllText(firefoxManifest)) as Dictionary<string, object>;
        Assert(!firefoxJson.ContainsKey("allowed_origins") && ((object[])firefoxJson["allowed_extensions"]).Length == 1 && (string)((object[])firefoxJson["allowed_extensions"])[0] == NativeHostRegistration.FirefoxExtensionId, "Firefox manifest allowlist");
        NativeHostRegistration.Disable(refreshCommands, BrowserTarget.Firefox, root);
        Assert(refreshCommands.ReadDefault(firefox) == null && refreshCommands.ReadDefault(shared) == manifestPath, "Firefox disable affected Chromium");

        var missingCommands = new MemoryRegistrationStore();
        missingCommands.Put(edge, otherInstall);
        NativeHostRegistration.ApplyRefreshRegistrationCommand(missingCommands, root,
            new[] { "--refresh-registration", "--BraveChrome" });
        Assert(missingCommands.ReadDefault(shared) == manifestPath,
            "explicit refresh did not recreate an erased registration");
        Assert(missingCommands.ReadDefault(edge) == otherInstall,
            "recreating the shared registration changed the unselected Edge registration");

        string installerRoot = Path.Combine(root, "installer-fixture");
        Directory.CreateDirectory(installerRoot);
        Directory.CreateDirectory(Path.Combine(installerRoot, "browser-extension"));
        File.WriteAllText(Path.Combine(installerRoot, "fluxodm-native-host.exe"), "host fixture");
        File.WriteAllText(Path.Combine(installerRoot, "fluxodm.exe"), "app fixture");
        File.WriteAllText(Path.Combine(installerRoot, "browser-extension", "manifest.json"), "{}");
        Directory.CreateDirectory(Path.Combine(installerRoot, "browser-extension-firefox"));
        File.WriteAllText(Path.Combine(installerRoot, "browser-extension-firefox", "manifest.json"), "{}");
        string[] installerSharedKeys = NativeHostRegistration.StoreExtensionRegistrySubKeys(BrowserTarget.BraveChrome);
        string[] installerEdgeKeys = NativeHostRegistration.StoreExtensionRegistrySubKeys(BrowserTarget.Edge);

        string userData = Path.Combine(installerRoot, "user-data");
        string chromeExtension = Path.Combine(userData, "Default", "Extensions", NativeHostRegistration.ChromeStoreExtensionId, "0.1.7");
        Directory.CreateDirectory(chromeExtension);
        Assert(NativeHostRegistration.StoreExtensionInstalled(userData, BrowserTarget.BraveChrome),
            "Chrome/Brave extension detection missed the Default profile");
        Directory.Delete(Path.Combine(userData, "Default"), true);
        string edgeExtension = Path.Combine(userData, "Profile 2", "Extensions", NativeHostRegistration.EdgeStoreExtensionId, "0.1.8");
        Directory.CreateDirectory(edgeExtension);
        Assert(NativeHostRegistration.StoreExtensionInstalled(userData, BrowserTarget.Edge),
            "Edge extension detection missed a secondary profile");
        Assert(!NativeHostRegistration.StoreExtensionInstalled(userData, BrowserTarget.BraveChrome),
            "extension detection accepted the wrong extension ID");

        var installerStore = new MemoryRegistrationStore();
        // Simulate a registry offer left by an older installer. It is removed only
        // because this install's ownership marker names that exact key.
        installerStore.PutValue(installerSharedKeys[0], "update_url", NativeHostRegistration.ChromeStoreUpdateUrl);
        installerStore.PutValue(installerSharedKeys[1], "update_url", "https://another-owner.example/update");
        installerStore.PutValue(installerEdgeKeys[0], "update_url", "https://another-owner.example/update");
        File.WriteAllText(Path.Combine(installerRoot, "store-extension-registration.txt"), installerSharedKeys[0]);
        NativeHostRegistration.ApplyInstallerSetupCommand(installerStore, installerRoot,
            new[] { "--installer-sync", "--BraveChrome", "--Edge", "--Firefox" });
        Assert(installerStore.ReadDefault(shared) == NativeHostRegistration.ManifestPath(installerRoot) &&
            installerStore.ReadDefault(edge) == NativeHostRegistration.ManifestPath(installerRoot),
            "installer did not register native messaging for both selected browser groups");
        Assert(installerStore.ReadDefault(firefox) == NativeHostRegistration.ManifestPath(installerRoot, BrowserTarget.Firefox), "installer did not register Firefox");
        Assert(installerStore.ReadValue(installerSharedKeys[0], "update_url") == null,
            "installer did not remove the legacy offer key it owned");
        Assert(installerStore.ReadValue(installerSharedKeys[1], "update_url") == "https://another-owner.example/update" &&
            installerStore.ReadValue(installerEdgeKeys[0], "update_url") == "https://another-owner.example/update",
            "installer modified extension registry values owned by another installation");
        Assert(!File.Exists(Path.Combine(installerRoot, "store-extension-registration.txt")),
            "installer left the legacy ownership marker behind");

        NativeHostRegistration.UninstallOwnedRegistrations(installerStore, installerRoot);
        Assert(installerStore.ReadDefault(shared) == null && installerStore.ReadDefault(edge) == null,
            "uninstall did not remove native host registrations owned by this install");
        Assert(installerStore.ReadDefault(firefox) == null, "uninstall did not remove owned Firefox registration");
        Assert(installerStore.ReadValue(installerSharedKeys[1], "update_url") == "https://another-owner.example/update" &&
            installerStore.ReadValue(installerEdgeKeys[0], "update_url") == "https://another-owner.example/update",
            "uninstall removed extension registry values owned by another installation");
        Assert(!File.Exists(Path.Combine(installerRoot, "store-extension-registration.txt")),
            "uninstall left its legacy ownership marker behind");

        var partialInstallerStore = new MemoryRegistrationStore();
        NativeHostRegistration.ApplyInstallerSetupCommand(partialInstallerStore, installerRoot,
            new[] { "--installer-sync", "--BraveChrome" });
        Assert(partialInstallerStore.ReadDefault(shared) == NativeHostRegistration.ManifestPath(installerRoot) &&
            partialInstallerStore.ReadDefault(edge) == null,
            "installer changed native host registration for an unselected browser");
        Assert(partialInstallerStore.ReadValue(installerSharedKeys[0], "update_url") == null &&
            partialInstallerStore.ReadValue(installerSharedKeys[1], "update_url") == null &&
            partialInstallerStore.ReadValue(installerEdgeKeys[0], "update_url") == null,
            "installer created extension offer registry entries for selected or unselected browsers");
        NativeHostRegistration.UninstallOwnedRegistrations(partialInstallerStore, installerRoot);

        Directory.Delete(root, true);
        Console.WriteLine("PASS: " + checks + " registration checks (store routing, installer sync, ownership-safe uninstall, foreign-install preservation).");
        return 0;
    }
}
