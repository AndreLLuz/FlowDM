// Helper Win32 isolado para os testes E2E da 0.1.2 (compilado em target/cloud-v012/bin).
// Uso: WinHelp.exe <state|accept> ... ; porta do servidor em CLOUD_TEST_PORT (padrao 19997).
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class WinHelp {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool SetWindowText(IntPtr h, string s);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, StringBuilder s);
  [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] static extern IntPtr SendTextValue(IntPtr h, uint m, IntPtr w, string s);
  [DllImport("user32.dll", EntryPoint="SendMessageW")] static extern IntPtr SendMsg(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", EntryPoint="PostMessageW")] static extern bool PostMsg(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool enable);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(uint pid);
  [DllImport("user32.dll")] static extern bool SetFocus(IntPtr h);

  static string Title(IntPtr h) {
    var b = new StringBuilder(1024);
    GetWindowText(h, b, b.Capacity);
    return Clean(b.ToString());
  }
  static string ClassName(IntPtr h) {
    var b = new StringBuilder(256);
    GetClassName(h, b, b.Capacity);
    return b.ToString();
  }
  static string Clean(string s) {
    return (s ?? "").Replace("|", "/").Replace("\r", " ").Replace("\n", " ");
  }
  static IntPtr FindMain() {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      if (GetWindow(h, 4) != IntPtr.Zero) return true;
      if (ClassName(h) != "FluxoDM.Native") return true;
      if (!Title(h).StartsWith("Flux Download Manager v")) return true;
      found = h;
      return false;
    }, IntPtr.Zero);
    return found;
  }
  static IntPtr FindConfirm() {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      if (ClassName(h) != "FluxoDM.Native") return true;
      if (GetDlgItem(h, 301) == IntPtr.Zero || GetDlgItem(h, 306) == IntPtr.Zero) return true;
      found = h;
      return false;
    }, IntPtr.Zero);
    return found;
  }
  static List<IntPtr> FindSaveDialogs() {
    string port = Environment.GetEnvironmentVariable("CLOUD_TEST_PORT");
    if (string.IsNullOrEmpty(port)) port = "19997";
    string needle = ":" + port;
    var list = new List<IntPtr>();
    EnumWindows((h, l) => {
      if (!IsWindowVisible(h)) return true;
      if (ClassName(h) != "#32770") return true;
      if (Title(h).IndexOf(needle, StringComparison.OrdinalIgnoreCase) >= 0) list.Add(h);
      return true;
    }, IntPtr.Zero);
    return list;
  }
  static IntPtr ChildById(IntPtr parent, int id) {
    IntPtr found = IntPtr.Zero;
    EnumChildWindows(parent, (ch, l) => {
      if (GetDlgCtrlID(ch) == id) { found = ch; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  static List<string> FindOtherFluxDialogs() {
    var list = new List<string>();
    EnumWindows((h, l) => {
      if (!IsWindowVisible(h)) return true;
      if (ClassName(h) != "#32770") return true;
      string t = Title(h);
      if (t.IndexOf("FluxoDM", StringComparison.OrdinalIgnoreCase) >= 0) list.Add(t);
      return true;
    }, IntPtr.Zero);
    return list;
  }
  static string Field(IntPtr parent, int id) {
    IntPtr c = GetDlgItem(parent, id);
    if (c == IntPtr.Zero) return "";
    int n = GetWindowTextLength(c);
    int cap = Math.Max(4096, n + 2);
    var b = new StringBuilder(cap);
    SendText(c, 0x000D, (IntPtr)cap, b);
    return Clean(b.ToString());
  }
  static string State() {
    IntPtr fg = GetForegroundWindow();
    uint fgPid; GetWindowThreadProcessId(fg, out fgPid);
    IntPtr main = FindMain();
    uint mainPid = 0; bool mainVis = false, mainIconic = false;
    if (main != IntPtr.Zero) { GetWindowThreadProcessId(main, out mainPid); mainVis = IsWindowVisible(main); mainIconic = IsIconic(main); }
    IntPtr confirm = FindConfirm();
    uint confirmPid = 0; bool confirmVis = false;
    if (confirm != IntPtr.Zero) { GetWindowThreadProcessId(confirm, out confirmPid); confirmVis = IsWindowVisible(confirm); }
    var saves = FindSaveDialogs();
    var titles = new List<string>();
    foreach (var s in saves) titles.Add(Title(s));
    var other = FindOtherFluxDialogs();
    return "STATE|" + fg.ToInt64() + "|" + fgPid + "|" + ClassName(fg) + "|" + Title(fg) + "|" +
      main.ToInt64() + "|" + mainPid + "|" + (mainVis ? "1" : "0") + "|" + (mainIconic ? "1" : "0") + "|" + (main != IntPtr.Zero ? Title(main) : "") + "|" +
      confirm.ToInt64() + "|" + confirmPid + "|" + (confirmVis ? "1" : "0") + "|" + (confirm != IntPtr.Zero && confirm == fg ? "1" : "0") + "|" +
      (confirm != IntPtr.Zero ? Field(confirm, 301) : "") + "|" + (confirm != IntPtr.Zero ? Field(confirm, 306) : "") + "|" +
      saves.Count + "|" + string.Join(";;", titles) + "|" + other.Count + "|" + string.Join(";;", other);
  }
  static int Fail(string msg) { Console.WriteLine("ERROR|" + Clean(msg)); return 2; }
  public static int Main(string[] args) {
    Console.OutputEncoding = Encoding.UTF8;
    string cmd = args.Length > 0 ? args[0] : "state";
    if (cmd == "state") { Console.WriteLine(State()); return 0; }
    if (cmd == "accept") {
      if (args.Length < 2) return Fail("accept requer destino");
      IntPtr c = FindConfirm(); if (c == IntPtr.Zero) return Fail("confirmacao ausente");
      string url = Field(c, 301);
      SendTextValue(GetDlgItem(c, 306), 0x000C, IntPtr.Zero, args[1]);
      PostMsg(c, 0x0111, (IntPtr)312, IntPtr.Zero);
      Console.WriteLine("ACCEPT|" + url); return 0;
    }
    if (cmd == "cancel") {
      IntPtr c = FindConfirm(); if (c == IntPtr.Zero) return Fail("confirmacao ausente");
      PostMsg(c, 0x0111, (IntPtr)313, IntPtr.Zero);
      Console.WriteLine("CANCEL|" + Field(c, 301)); return 0;
    }
    if (cmd == "save-accept") {
      if (args.Length < 2) return Fail("save-accept requer nome");
      var saves = FindSaveDialogs(); if (saves.Count == 0) return Fail("dialogo Salvar como ausente");
      IntPtr d = saves[0];
      IntPtr edit = ChildById(d, 1001);
      if (edit == IntPtr.Zero) return Fail("campo de nome ausente");
      SendTextValue(edit, 0x000C, IntPtr.Zero, args[1]);
      IntPtr button = ChildById(d, 1);
      if (button == IntPtr.Zero) return Fail("botao Salvar ausente");
      PostMsg(d, 0x0111, (IntPtr)1, button);
      Console.WriteLine("SAVE_ACCEPT|" + Title(d) + "|" + args[1]); return 0;
    }
    if (cmd == "save-cancel") {
      var saves = FindSaveDialogs(); if (saves.Count == 0) return Fail("dialogo Salvar como ausente");
      PostMsg(saves[0], 0x0111, (IntPtr)2, IntPtr.Zero);
      Console.WriteLine("SAVE_CANCEL|" + Title(saves[0])); return 0;
    }
    if (cmd == "hide-main") {
      IntPtr m = FindMain(); if (m == IntPtr.Zero) return Fail("janela principal ausente");
      PostMsg(m, 0x0010, IntPtr.Zero, IntPtr.Zero);
      Console.WriteLine("HIDE_MAIN|" + m.ToInt64()); return 0;
    }
    if (cmd == "minimize-main") {
      IntPtr m = FindMain(); if (m == IntPtr.Zero) return Fail("janela principal ausente");
      ShowWindow(m, 6); Console.WriteLine("MINIMIZE_MAIN|" + m.ToInt64()); return 0;
    }
    if (cmd == "show-main") {
      IntPtr m = FindMain(); if (m == IntPtr.Zero) return Fail("janela principal ausente");
      ShowWindow(m, 5); Console.WriteLine("SHOW_MAIN|" + m.ToInt64()); return 0;
    }
    if (cmd == "set-title") {
      if (args.Length < 2) return Fail("set-title requer titulo");
      IntPtr m = FindMain(); if (m == IntPtr.Zero) return Fail("janela principal ausente");
      SendTextValue(m, 0x000C, IntPtr.Zero, args[1]); Console.WriteLine("SET_TITLE|" + Title(m)); return 0;
    }
    if (cmd == "focus") {
      if (args.Length < 2) return Fail("focus requer pid");
      uint wanted = uint.Parse(args[1]);
      IntPtr target = IntPtr.Zero;
      EnumWindows((h, l) => {
        uint pid; GetWindowThreadProcessId(h, out pid);
        if (pid != wanted || !IsWindowVisible(h)) return true;
        if (ClassName(h) != "Chrome_WidgetWin_1" || Title(h).Length == 0) return true;
        target = h; return false;
      }, IntPtr.Zero);
      if (target == IntPtr.Zero) return Fail("janela do navegador ausente");
      IntPtr fg = GetForegroundWindow();
      uint fgPid; uint fgThread = GetWindowThreadProcessId(fg, out fgPid);
      uint cur = GetCurrentThreadId();
      bool attached = fgThread != 0 && fgThread != cur && AttachThreadInput(cur, fgThread, true);
      AllowSetForegroundWindow(wanted);
      BringWindowToTop(target); SetForegroundWindow(target);
      if (attached) AttachThreadInput(cur, fgThread, false);
      IntPtr now = GetForegroundWindow();
      Console.WriteLine("FOCUS|" + target.ToInt64() + "|" + now.ToInt64() + "|" + (now == target ? "1" : "0")); return now == target ? 0 : 1;
    }
    if (cmd == "close-main") {
      IntPtr m = FindMain(); if (m == IntPtr.Zero) return Fail("janela principal ausente");
      PostMsg(m, 0x0111, (IntPtr)199, IntPtr.Zero);
      Console.WriteLine("CLOSE_MAIN|" + m.ToInt64()); return 0;
    }
    return Fail("comando desconhecido: " + cmd);
  }
}
