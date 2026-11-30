import { useEffect, useState, type PointerEvent } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Activity, ArrowRight, Check, ChevronDown, ChevronUp, CircleHelp, Eye, EyeOff, Languages, LockKeyhole, MessageCircle, Mic2, Monitor, Pause, Play, Settings2, ShieldCheck, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { command, native } from "../lib/tauri";

type View = "setup" | "notch" | "main";
type Config = { provider: string; model: string; endpoint: string; apiKey: string; language: string; persona: string; context: string; replyLength: string; typingDelayMs: number; autoSend: boolean; monitorId: number|null };
type Preview = { dataUrl: string; width: number; height: number; monitorId: number };
type DisplayInfo = { id: number; name: string; width: number; height: number; isPrimary: boolean };
type Calibration = { monitorId: number; x: number; y: number; width: number; height: number; screenWidth: number; screenHeight: number; inputX?: number | null; inputY?: number | null };
type Decision = { newIncomingMessage: boolean; detectedSenderText: string; shouldReply: boolean; replyText: string; needsHumanAttention: boolean; reason: string };
type SentReply = Decision & { sentAt: number };
type PermissionInfo = { required: boolean; granted: boolean; description: string; settings_url?: string };
type PermissionStatus = { platform: string; wayland: boolean; screen_capture: PermissionInfo; input_automation: PermissionInfo; pipewire_running: boolean; portal_available: boolean };
const defaults: Config = { provider: "OpenAI", model: "gpt-4o-mini", endpoint: "https://api.openai.com/v1", apiKey: "", language: "Match the conversation", persona: "Keep it chill, natural, and concise. Sound like me—not like an assistant.", context: "", replyLength: "Short", typingDelayMs: 2200, autoSend: false, monitorId: null };
const providerEndpoints: Record<string, string> = {
  OpenAI: "https://api.openai.com/v1",
  OpenRouter: "https://openrouter.ai/api/v1",
  "Gemini compatible": "https://generativelanguage.googleapis.com/v1beta/openai",
  Groq: "https://api.groq.com/openai/v1",
  Anthropic: "https://api.anthropic.com",
  DeepSeek: "https://api.deepseek.com",
  Mistral: "https://api.mistral.ai/v1",
  "xAI": "https://api.x.ai/v1",
  NVIDIA: "https://integrate.api.nvidia.com/v1",
  Ollama: "http://localhost:11434/v1",
};
const providers = ["OpenAI", "Anthropic", "OpenRouter", "Gemini compatible", "DeepSeek", "Mistral", "xAI", "Groq", "NVIDIA", "Ollama", "Custom"];

const MIN_REGION_WIDTH = 60;
const MIN_REGION_HEIGHT = 30;

function ComposerLine({ calibration, preview }: { calibration: Calibration; preview: Preview }) {
  const regionCenterX = calibration.x + calibration.width / 2;
  const regionCenterY = calibration.y + calibration.height / 2;
  const dx = (calibration.inputX ?? 0) - regionCenterX;
  const dy = (calibration.inputY ?? 0) - regionCenterY;
  const lineLeft = Math.min(calibration.inputX ?? 0, regionCenterX) / preview.width * 100;
  const lineTop = Math.min(calibration.inputY ?? 0, regionCenterY) / preview.height * 100;
  const lineWidth = Math.abs(dx) / preview.width * 100;
  const lineHeight = Math.abs(dy) / preview.height * 100;
  const x2 = dx / preview.width * 100;
  const y2 = dy / preview.height * 100;

  return (
    <svg className="composer-line outside-region" style={{
      left: `${lineLeft}%`,
      top: `${lineTop}%`,
      width: `${lineWidth}%`,
      height: `${lineHeight}%`,
      position: 'absolute',
      pointerEvents: 'none',
    }}>
      <line x1="0" y1="0" x2={`${x2}%`} y2={`${y2}%`} />
    </svg>
  );
}

function ComposerMarker({ calibration, preview, isOutside }: { calibration: Calibration; preview: Preview; isOutside: boolean }) {
  return (
    <div
      className={`composer-marker ${isOutside ? 'outside-region' : ''}`}
      style={{
        left: `${(calibration.inputX ?? 0) / preview.width * 100}%`,
        top: `${(calibration.inputY ?? 0) / preview.height * 100}%`,
      }}
    />
  );
}

function SelectionRect({ calibration, preview, isTooSmall }: { calibration: Calibration; preview: Preview; isTooSmall: boolean }) {
  return (
    <div
      className={`selection-rect ${isTooSmall ? 'too-small' : 'valid'}`}
      style={{
        left: `${calibration.x / preview.width * 100}%`,
        top: `${calibration.y / preview.height * 100}%`,
        width: `${calibration.width / preview.width * 100}%`,
        height: `${calibration.height / preview.height * 100}%`,
      }}
    />
  );
}

function CalibrationPreview({ preview, calibration, markingComposer, MIN_REGION_WIDTH, MIN_REGION_HEIGHT, onPointerDown, onPointerMove, onPointerUp, onPointerCancel }: { preview: Preview | null; calibration: Calibration | null; markingComposer: boolean; MIN_REGION_WIDTH: number; MIN_REGION_HEIGHT: number; onPointerDown: (e: PointerEvent<HTMLImageElement>) => void; onPointerMove: (e: PointerEvent<HTMLImageElement>) => void; onPointerUp: (e: PointerEvent<HTMLImageElement>) => void; onPointerCancel: () => void }) {
  if (!preview) return null;

  const p = preview; // non-null after check
  const isTooSmall = calibration && (calibration.width < MIN_REGION_WIDTH || calibration.height < MIN_REGION_HEIGHT);
  const isOutside = calibration && calibration.inputX != null && calibration.inputY != null && (
    calibration.inputX < calibration.x ||
    calibration.inputX >= calibration.x + calibration.width ||
    calibration.inputY < calibration.y ||
    calibration.inputY >= calibration.y + calibration.height
  );

  return (
    <div className="preview-frame">
      <img
        src={p.dataUrl}
        alt="Screen preview for choosing the chat area"
        draggable={false}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
      />
      {calibration && calibration.width > 0 && (
        <>
          <SelectionRect calibration={calibration} preview={p} isTooSmall={!!isTooSmall} />
          {calibration.inputX != null && calibration.inputY != null && (
            <>
              {isOutside && <ComposerLine calibration={calibration} preview={p} />}
              <ComposerMarker calibration={calibration} preview={p} isOutside={!!isOutside} />
            </>
          )}
          {markingComposer && <div className="calibration-hint">Click the chat composer (can be outside the message region)</div>}
        </>
      )}
    </div>
  );
}

function App() {
  const [view, setView] = useState<View>(() => new URLSearchParams(location.search).get("view") as View || "setup");
  const [tab, setTab] = useState("Persona");
  const [config, setConfig] = useState(defaults);
  const [tested, setTested] = useState(false);
  const [connectionLatency, setConnectionLatency] = useState<number|null>(null);
  const [testing, setTesting] = useState(false);
  const [error, setError] = useState("");
  const [active, setActive] = useState(false);
  const [emergencyShortcut, setEmergencyShortcut] = useState("Ctrl + Shift + X");
  const [expanded, setExpanded] = useState(false);
  const [pinnedExpanded, setPinnedExpanded] = useState(false);
  const [showKey, setShowKey] = useState(false);
  const [contextOpen, setContextOpen] = useState(false);
  const [models, setModels] = useState<string[]>([]);
  const [loadingModels, setLoadingModels] = useState(false);
  const [detectingRegion, setDetectingRegion] = useState(false);
  const [displays, setDisplays] = useState<DisplayInfo[]>([]);
  const [selectedMonitorId, setSelectedMonitorId] = useState<number|null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [calibration, setCalibration] = useState<Calibration | null>(null);
  const [selectionStart, setSelectionStart] = useState<{x:number;y:number}|null>(null);
  const [markingComposer, setMarkingComposer] = useState(false);
  const [suggestion, setSuggestion] = useState<Decision|null>(null);
  const [sentReplies, setSentReplies] = useState<SentReply[]>([]);
  const [monitorStatus, setMonitorStatus] = useState("");
  const [humanAttention, setHumanAttention] = useState("");
  const [desktopGuidance, setDesktopGuidance] = useState("");
  const [copied, setCopied] = useState(false);
const [permissions, setPermissions] = useState<PermissionStatus | null>(null);
const [checkingPermissions, setCheckingPermissions] = useState(false);

  useEffect(() => {
    if (native) command<boolean>("is_monitoring").then(setActive).catch(() => {});
    if (native) command<string>("emergency_shortcut").then(setEmergencyShortcut).catch(() => {});
    if (native) command<string|null>("desktop_guidance").then(message => setDesktopGuidance(message ?? "")).catch(() => {});
    if (native) command<PermissionStatus>("check_permissions").then(setPermissions).catch(() => {});
    const v = new URLSearchParams(location.search).get("view");
    const initialTab = new URLSearchParams(location.search).get("tab");
    if (initialTab) setTab(initialTab);
    if (v === "notch" || v === "main") setView(v);
    if (native) command<Config | null>("load_config").then(c => {
      if (c) setConfig({ ...defaults, ...c });
    }).catch(() => {});
  }, []);
  useEffect(() => {
    if (!native) return;
    let unlisten: Array<() => void> = [];
    let disposed = false;
    Promise.all([
      listen<Decision>("decoyme-suggestion", event => setSuggestion(event.payload)),
      listen<Decision>("decoyme-reply-sent", event => setSentReplies(items => [{...event.payload, sentAt:Date.now()}, ...items].slice(0, 8))),
      listen<string>("decoyme-status", event => setMonitorStatus(event.payload)),
      listen<string>("decoyme-human-attention", event => setHumanAttention(event.payload)),
      listen("decoyme-stopped", () => setActive(false)),
    ]).then(handles => {
      if (disposed) handles.forEach(stop => stop());
      else unlisten = handles;
    }).catch(() => {});
    return () => { disposed = true; unlisten.forEach(stop => stop()); };
  }, []);
  useEffect(() => {
    if (native && view === "main" && tab === "Calibration") {
      Promise.all([
        command<DisplayInfo[]>("list_displays"),
        command<Config|null>("load_config"),
      ]).then(async ([available, savedConfig]) => {
        setDisplays(available);
        const preferred = savedConfig?.monitorId;
        const selected = available.find(display=>display.id===preferred)?.id ?? available.find(display=>display.isPrimary)?.id ?? available[0]?.id ?? null;
        setSelectedMonitorId(selected);
        if (selected != null) {
          setConfig(current=>({...current,monitorId:selected}));
          setCalibration(await command<Calibration|null>("load_screen_calibration",{monitorId:selected}));
        } else {
          setCalibration(null);
        }
      }).catch(e => setError(String(e)));
    }
  }, [view, tab]);
  const update = (key: keyof Config, value: string) => {
    setConfig(c => ({ ...c, [key]: value }));
    if (key === "apiKey" || key === "endpoint") setModels([]);
    setTested(false);
    setConnectionLatency(null);
    setError("");
  };
  const updateProvider = (provider: string) => {
    setConfig(current => ({
      ...current,
      provider,
      endpoint: providerEndpoints[provider] ?? current.endpoint,
      model: provider === "Gemini compatible" || provider === "NVIDIA" ? "" : provider === "Anthropic" ? "claude-sonnet-4-5" : provider === "DeepSeek" ? "deepseek-chat" : provider === "Mistral" ? "mistral-small-latest" : provider === "xAI" ? "grok-2-latest" : current.provider === "Gemini compatible" ? defaults.model : current.model,
    }));
    setModels([]);
    setTested(false);
    setConnectionLatency(null);
    setError("");
  };
  const loadModels = async () => {
    setLoadingModels(true);
    setError("");
    try {
      const available = await command<string[]>("list_provider_models", { config });
      setModels(available);
      setConfig(current => ({
        ...current,
        model: available.includes(current.model) ? current.model : (available[0] ?? ""),
      }));
    } catch (e) {
      setError(native ? String(e) : "Run this inside the desktop app to load models for your API key.");
    } finally {
      setLoadingModels(false);
    }
  };
  const test = async () => {
    setTesting(true); setError(""); setTested(false);
    setConnectionLatency(null);
    try { const latency=await command<number>("test_connection", { config }); setConnectionLatency(latency); setTested(true); }
    catch (e) { if (!native) { setError("Run this inside the desktop app to test your model connection."); } else setError(String(e)); }
    finally { setTesting(false); }
  };
  const testAndContinue = async () => {
    if (!tested) {
      setTesting(true);
      setError("");
      try {
        const latency=await command<number>("test_connection", { config });
        setConnectionLatency(latency);
        setTested(true);
      } catch (e) {
        setError(native ? String(e) : "Run this inside the desktop app to test your model connection.");
        setTesting(false);
        return;
      }
      setTesting(false);
    }
    await save();
  };
  const save = async () => {
    try { if (native) await command("save_config", { config }); setView("notch"); }
    catch (e) { setError(String(e)); }
  };
  const showMain = async (target: string) => {
    setTab(target);
    if (native) {
      try { await command("open_main", { tab: target }); }
      catch (e) { setError(String(e)); }
      return;
    }
    setView("main");
  };
  const start = async () => {
    setError("");
    if (!active) setHumanAttention("");
    try { if (native) await command(active ? "stop_monitor" : "start_monitor"); setActive(!active); }
    catch (e) { setError(String(e)); }
  };
  const capturePreview = async () => {
    setError("");
    try {
      const shot = await command<Preview>("capture_screen_preview", {monitorId:selectedMonitorId});
      setPreview(shot);
      setCalibration(null);
    } catch (e) { setError(String(e)); }
  };
  const detectRegion = async () => {
    setDetectingRegion(true);
    setError("");
    try {
      const shot = await command<Preview>("capture_screen_preview", {monitorId:selectedMonitorId});
      setPreview(shot);
      const found = await command<Calibration|null>("detect_chat_region", {
        dataUrl: shot.dataUrl, width: shot.width, height: shot.height, monitorId: shot.monitorId,
      });
      setCalibration(found);
      setSelectionStart(null);
      setMarkingComposer(false);
      setMonitorStatus(found ? "Vision found and saved a chat region. Review the outline and composer marker." : "Vision could not locate a chat confidently. Drag to select the region and mark the composer point.");
    } catch (e) { setError(String(e)); }
    finally { setDetectingRegion(false); }
  };
  const chooseDisplay = async (monitorId:number) => {
    setSelectedMonitorId(monitorId);
    setConfig(current=>({...current,monitorId}));
    setPreview(null);
    setCalibration(null);
    setSelectionStart(null);
    setError("");
    try { await command("select_monitor",{monitorId}); setCalibration(await command<Calibration|null>("load_screen_calibration",{monitorId})); }
    catch(e) { setError(String(e)); }
  };
  const mapPointerToImage = (event: PointerEvent<HTMLImageElement>) => {
    if (!preview) return null;
    const img = event.currentTarget;
    const bounds = img.getBoundingClientRect();
    // preview.width/height from Rust are the ACTUAL captured image dimensions (physical pixels from xcap)
    // These are the source of truth for coordinate mapping
    const imageWidth = preview.width;
    const imageHeight = preview.height;
    // naturalWidth/naturalHeight are browser's intrinsic dimensions of the rendered image
    // For data URLs, these should match imageWidth/imageHeight
    const naturalWidth = img.naturalWidth;
    const naturalHeight = img.naturalHeight;
    // Debug: check if natural dimensions match expected
    if (naturalWidth && naturalHeight) {
      console.log('[DEBUG] Image dimensions check', {
        preview: { width: preview.width, height: preview.height },
        natural: { width: naturalWidth, height: naturalHeight },
        match: naturalWidth === preview.width && naturalHeight === preview.height
      });
    }
    // Use preview dimensions as source of truth (actual capture size)
    // Fall back to natural if preview not available
    const effectiveWidth = imageWidth || naturalWidth || 0;
    const effectiveHeight = imageHeight || naturalHeight || 0;
    // Guard against zero/invalid bounds (image not rendered yet)
    if (bounds.width <= 0 || bounds.height <= 0 || effectiveWidth <= 0 || effectiveHeight <= 0) {
      console.warn('[DEBUG] mapPointerToImage: invalid bounds or dimensions', {
        bounds,
        naturalWidth,
        naturalHeight,
        previewWidth: preview.width,
        previewHeight: preview.height,
        effectiveWidth,
        effectiveHeight
      });
      return null;
    }
    // Scale factor from CSS pixels (bounds) to image pixels (effective)
    const scaleX = effectiveWidth / bounds.width;
    const scaleY = effectiveHeight / bounds.height;
    // Clamp scale to reasonable range (0.1x to 10x) to catch anomalies
    const safeScaleX = Math.max(0.1, Math.min(10, scaleX));
    const safeScaleY = Math.max(0.1, Math.min(10, scaleY));
    const x = Math.max(0, Math.min(effectiveWidth, Math.round((event.clientX - bounds.left) * safeScaleX)));
    const y = Math.max(0, Math.min(effectiveHeight, Math.round((event.clientY - bounds.top) * safeScaleY)));
    // DEBUG: Log coordinate mapping
    console.log('[DEBUG] mapPointerToImage', {
      client: { x: event.clientX, y: event.clientY },
      bounds: { left: bounds.left, top: bounds.top, width: bounds.width, height: bounds.height },
      effective: { width: effectiveWidth, height: effectiveHeight },
      scale: { x: scaleX, y: scaleY },
      safeScale: { x: safeScaleX, y: safeScaleY },
      result: { x, y },
      preview: { width: preview.width, height: preview.height }
    });
    return { x, y };
  };

  const selectRegion = (event: PointerEvent<HTMLImageElement>, isStart: boolean) => {
    const mapped = mapPointerToImage(event);
    if (!mapped) return;
    const { x, y } = mapped;
    if (isStart) {
      setSelectionStart({x, y});
      setCalibration({monitorId: preview!.monitorId, x, y, width: 0, height: 0, screenWidth: preview!.width, screenHeight: preview!.height, inputX: null, inputY: null});
      event.currentTarget.setPointerCapture(event.pointerId);
    } else if (selectionStart) {
      setCalibration({monitorId: preview!.monitorId, x: Math.min(selectionStart.x,x), y: Math.min(selectionStart.y,y), width: Math.abs(x-selectionStart.x), height: Math.abs(y-selectionStart.y), screenWidth: preview!.width, screenHeight: preview!.height, inputX: null, inputY: null});
    }
  };
  const selectComposer = (event: PointerEvent<HTMLImageElement>) => {
    if (!preview || !calibration || calibration.width < MIN_REGION_WIDTH || calibration.height < MIN_REGION_HEIGHT) return;
    const mapped = mapPointerToImage(event);
    if (!mapped) return;
    const { x: inputX, y: inputY } = mapped;
    setCalibration(current => current ? {...current, inputX, inputY} : current);
    setMarkingComposer(false);
    setError("");
  };
  const saveCalibration = async () => {
    if (!calibration || calibration.width < MIN_REGION_WIDTH || calibration.height < MIN_REGION_HEIGHT) {
      setError(`Drag a region at least ${MIN_REGION_WIDTH} × ${MIN_REGION_HEIGHT} pixels around the chat conversation.`);
      return;
    }
    if (config.autoSend && (calibration.inputX == null || calibration.inputY == null)) {
      setError("Mark the chat composer position before saving because automatic sending is enabled.");
      return;
    }
    try {
      await command("save_screen_calibration", { calibration });
      setError("");
      setMonitorStatus("Chat region saved on this device.");
    } catch (e) { setError(String(e)); }
  };
  const copySuggestion = async (text: string) => {
    try {
      try {
        if (!navigator.clipboard?.writeText) throw new Error("Clipboard API unavailable");
        await navigator.clipboard.writeText(text);
      } catch {
        await command("copy_reply_to_clipboard", { text });
      }
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch (e) { setError(String(e)); }
  };
  const closeMain = async () => {
    if (native) {
      try { await command("return_to_notch"); }
      catch (e) { setError(String(e)); }
      return;
    }
    setView("notch");
  };
  const resizeNotch = (next: boolean) => {
    setExpanded(next);
    if (native) command("set_notch_expanded", { expanded: next }).catch(() => {});
  };
  const togglePinnedExpansion = () => {
    const next = !pinnedExpanded;
    setPinnedExpanded(next);
    resizeNotch(next);
  };

  const canMarkComposer = preview && calibration && calibration.width >= MIN_REGION_WIDTH && calibration.height >= MIN_REGION_HEIGHT;

  return (
    <div className={`shell ${view}`}>
      <AnimatePresence mode="wait">
        {view === "setup" && (
          <motion.main
            key="setup"
            className="setup-card"
            initial={{ opacity: 0, y: 14, scale: .985 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, scale: .98 }}
            transition={{ duration: .28 }}
          >
            <header className="brand"><img className="brand-mark" src="/decoyme-mark.svg" alt=""/><span>DECOYME</span><span className="local-tag"><LockKeyhole size={11}/> PRIVATE BY DESIGN</span></header>
            <div className="setup-heading"><div className="eyebrow">YOUR PERSONAL REPLY COMPANION</div><h1>Let's make it<br/><span>sound like you.</span></h1><p>Connect a vision model and set the tone. Your setup stays on this device.</p></div>
            <section className="form-section">
              <div className="section-title"><span className="step">01</span><div><b>AI connection</b><small>Choose a model that can understand images</small></div></div>
              <div className="field-row">
                <label className="field"><span>PROVIDER</span><div className="select-wrap"><select value={config.provider} onChange={e => updateProvider(e.target.value)}>{providers.map(x=><option key={x}>{x}</option>)}</select><ChevronDown size={14}/></div></label>
                <label className="field"><span>MODEL</span><div className="model-control">{models.length ? <select className="model-select" value={config.model} onChange={e => update("model", e.target.value)}>{models.map(model => <option key={model} value={model}>{model}</option>)}</select> : <input value={config.model} onChange={e => update("model", e.target.value)} placeholder="Enter model ID"/>}<button className="load-models-btn" onClick={loadModels} disabled={loadingModels || (!config.apiKey.trim() && config.provider !== "Ollama")}>{loadingModels ? "..." : "Load"}</button></div></label>
              </div>
              <label className="field full"><span>API ENDPOINT</span><input value={config.endpoint} onChange={e => update("endpoint", e.target.value)} placeholder="https://api.openai.com/v1"/></label>
              {config.provider !== "Ollama" && <label className="field full"><span>API KEY</span><div className="secret"><input type={showKey ? "text" : "password"} value={config.apiKey} onChange={e => update("apiKey", e.target.value)} placeholder="Paste your key"/><button className="icon-btn" onClick={() => setShowKey(!showKey)} aria-label="Toggle key visibility">{showKey ? <EyeOff size={15}/> : <Eye size={15}/>}</button></div></label>}
              <button className={`test-btn ${tested ? "success" : ""}`} onClick={test} disabled={testing}><span>{testing ? <span className="spinner"/> : tested ? <Check size={15}/> : <Activity size={15}/>}</span>{testing ? "Checking vision connection..." : tested ? "Vision connection verified" : "Test connection"}<span className="test-tail">{tested ? `${connectionLatency??"—"} ms` : "OPTIONAL"}</span></button>
            </section>
            <section className="form-section personality">
              <div className="section-title"><span className="step">02</span><div><b>Your personality</b><small>Small details make it feel like you</small></div></div>
              <label className="field full"><span>LANGUAGE</span><div className="select-wrap"><Languages size={15}/><select value={config.language} onChange={e => update("language", e.target.value)}>{["Match the conversation","English","Hinglish","Hindi","Spanish"].map(x=><option key={x}>{x}</option>)}</select><ChevronDown size={14}/></div></label>
              <label className="field full"><span>HOW SHOULD IT SOUND?</span><textarea value={config.persona} onChange={e => update("persona", e.target.value)} rows={2}/></label>
              <div className="chips">{["Chill & short","Playful","Casual Hinglish","Polite & busy"].map((x,i)=><button key={x} onClick={()=>update("persona",["Keep replies chill, short, and natural.","Be playful and warm, but never overdo it.","Talk casually in Hinglish, like a close friend.","Be polite and friendly, while keeping replies brief."][i])}>{x}</button>)}</div>
            </section>
            {error && <div className="inline-error"><CircleHelp size={14}/>{error}</div>}
            <button className="launch-btn" onClick={testAndContinue} disabled={testing}><span>{testing ? "Testing connection..." : tested ? "Save & open DecoyMe" : "Test and continue"}</span><ArrowRight size={17}/></button>
            <div className="footnote"><ShieldCheck size={13}/> Nothing is sent until you press Start. You stay in control.</div>
          </motion.main>
        )}
        {view === "notch" && (
          <motion.main
            key="notch"
            className="notch-wrap"
            onMouseEnter={()=>{if(!pinnedExpanded)resizeNotch(true)}}
            onMouseLeave={()=>{if(!pinnedExpanded)resizeNotch(false)}}
            initial={{ opacity: 0, y: -12, scale: .96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ type:"spring", stiffness:340, damping:28 }}
          >
            <motion.div className="notch" layout transition={{ type:"spring", stiffness:320, damping:28 }}>
              <div className="notch-head"><div className="notch-drag" data-tauri-drag-region><div className={`live-dot ${active?"on":""}`}/><span className="notch-name">decoy<span>me</span></span></div><span className="status">{active?"READY · WATCHING":"READY WHEN YOU ARE"}</span><button className="notch-start" onClick={start}>{active?<Pause size={13} fill="currentColor"/>:<Play size={13} fill="currentColor"/>}{active?"Stop":"Start"}</button><button className="notch-expand" onClick={togglePinnedExpansion} aria-label={pinnedExpanded ? "Collapse controls" : "Show controls"} title={pinnedExpanded ? "Collapse controls" : "Show controls"}>{expanded ? <ChevronUp size={15}/> : <ChevronDown size={15}/>}</button><button className="notch-settings" onClick={()=>showMain("AI connection")} aria-label="Open settings"><Settings2 size={15}/></button></div>
              <AnimatePresence>
                {expanded && (
                  <motion.div className="notch-detail" initial={{height:0,opacity:0}} animate={{height:"auto",opacity:1}} exit={{height:0,opacity:0}}>
                    <div className={`ticker ${humanAttention?"attention":""}`}><span className="ticker-wave"><i/><i/><i/><i/><i/></span>{humanAttention||monitorStatus|| (active?(config.autoSend?"Monitoring selected region · Auto-send enabled":"Monitoring selected region · Replies need your approval"):"Select a region in Settings → Calibration to enable monitoring.")}</div>
                    {suggestion && <div className="suggestion-card notch-suggestion"><span>REPLY SUGGESTION</span><p>{suggestion.replyText}</p><button onClick={()=>copySuggestion(suggestion.replyText)}>{copied?"Copied":"Copy reply"}</button><button className="dismiss-suggestion" onClick={()=>setSuggestion(null)}>Dismiss</button></div>}
                    {error && <div className="inline-error" role="alert">{error}</div>}
                    <div className="notch-actions"><button onClick={()=>showMain("Persona")}><MessageCircle size={13}/> Persona</button><button onClick={()=>showMain("Calibration")}><Monitor size={13}/> Calibrate</button><button onClick={()=>showMain("Activity")}><Activity size={13}/> Activity</button><button onClick={()=>showMain("AI connection")}><Settings2 size={13}/> Settings</button></div>
                  </motion.div>
                )}
              </AnimatePresence>
            </motion.div>
          </motion.main>
        )}
        {view === "main" && (
          <motion.main key="main" className="main-panel" initial={{opacity:0,x:12}} animate={{opacity:1,x:0}} exit={{opacity:0,x:8}}>
            <header className="panel-top"><div className="brand"><img className="brand-mark" src="/decoyme-mark.svg" alt=""/><span>DECOYME</span></div><button className="icon-btn close" onClick={closeMain}><X size={17}/></button></header>
            <div className="panel-title"><div className="eyebrow">YOUR SPACE</div><h2>Make it yours.</h2><p>You're always in control of what gets sent.</p></div>
            <nav className="tabs">{["Persona","AI connection","Calibration","Permissions","Safety","Activity"].map((t,i)=><button className={tab===t?"selected":""} key={t} onClick={()=>setTab(t)}>{[<MessageCircle size={14}/>,<Mic2 size={14}/>,<Monitor size={14}/>,<ShieldCheck size={14}/>,<ShieldCheck size={14}/>,<Activity size={14}/>][i]}{t}</button>)}</nav>
            <AnimatePresence mode="wait">
              <motion.section key={tab} className="tab-content" initial={{opacity:0,y:5}} animate={{opacity:1,y:0}} exit={{opacity:0,y:-4}}>
                {tab==="Persona" && (
                  <>
                    <h3>Voice & personality</h3>
                    <p className="subtext">A little guidance goes a long way.</p>
                    <label className="field full"><span>LANGUAGE</span><div className="select-wrap"><Languages size={15}/><select value={config.language} onChange={e=>update("language",e.target.value)}>{["Match the conversation","English","Hinglish","Hindi","Spanish"].map(x=><option key={x}>{x}</option>)}</select><ChevronDown size={14}/></div></label>
                    <label className="field full"><span>YOUR STYLE</span><textarea rows={4} value={config.persona} onChange={e=>update("persona",e.target.value)}/></label>
                    <div className="context-control"><button className="context-toggle" onClick={()=>setContextOpen(open=>!open)} aria-expanded={contextOpen}>{config.context.trim()?"Edit context":"Set context"}</button>{contextOpen&&<div className="context-editor"><label className="field full"><span>CHAT CONTEXT</span><textarea rows={4} maxLength={2000} value={config.context} onChange={e=>update("context",e.target.value)} placeholder="Who are you chatting with? What background would help DecoyMe understand the conversation?"/></label><div className="context-note"><span>Sent with the selected chat region to your configured AI provider.</span><button onClick={()=>update("context","")} disabled={!config.context}>Clear context</button></div></div>}</div>
                    <div className="setting-row"><div><b>Reply length</b><small>Keep replies concise by default</small></div><select className="mini-select" value={config.replyLength} onChange={e=>setConfig(current=>({...current,replyLength:e.target.value}))}><option>Short</option><option>Medium</option></select></div>
                    <div className="setting-row"><div><b>Typing delay</b><small>Wait before a reply is pasted and sent</small></div><select className="mini-select" value={config.typingDelayMs} onChange={e=>setConfig(current=>({...current,typingDelayMs:Number(e.target.value)}))}><option value={1500}>Fast · 1.5 sec</option><option value={2200}>Natural · 2.2 sec</option><option value={3000}>Slow · 3 sec</option></select></div>
                  </>
                )}
                {tab==="AI connection" && (
                  <>
                    <h3>AI connection</h3>
                    <p className="subtext">Your model receives only the chat region you choose.</p>
                    <label className="field full"><span>PROVIDER</span><select value={config.provider} onChange={e=>updateProvider(e.target.value)}>{providers.map(x=><option key={x}>{x}</option>)}</select></label>
                    <label className="field full"><span>MODEL</span><div className="model-control">{models.length ? <select className="model-select" value={config.model} onChange={e => update("model", e.target.value)}>{models.map(model => <option key={model} value={model}>{model}</option>)}</select> : <input value={config.model} onChange={e=>update("model",e.target.value)}/>}<button className="load-models-btn" onClick={loadModels} disabled={loadingModels || (!config.apiKey.trim() && config.provider !== "Ollama")}>{loadingModels ? "Loading..." : "Load models"}</button></div></label>
                    <label className="field full"><span>ENDPOINT</span><input value={config.endpoint} onChange={e=>update("endpoint",e.target.value)}/></label>
                    {config.provider !== "Ollama" && <label className="field full"><span>API KEY</span><input type="password" value={config.apiKey} onChange={e=>update("apiKey",e.target.value)}/></label>}
                    <button className="test-btn" onClick={test} disabled={testing}><Activity size={15}/>{testing ? "Checking vision connection..." : tested ? `Vision connection verified · ${connectionLatency??"—"} ms` : "Test connection"}</button>
                    {error && <div className="inline-error">{error}</div>}
                  </>
                )}
                {tab==="Calibration" && (
                  <>
                    <h3>Choose a chat region</h3>
                    <p className="subtext">Auto-detect sends one full-screen image to your configured vision provider only after you click it. Or select the chat region manually; screenshots are not saved.</p>
                    {displays.length>1 && <label className="field full display-picker"><span>DISPLAY</span><select value={selectedMonitorId??""} onChange={e=>chooseDisplay(Number(e.target.value))}>{displays.map(display=><option key={display.id} value={display.id}>{display.name} · {display.width} × {display.height}{display.isPrimary?" · Primary":""}</option>)}</select></label>}
                    <div className="calibration-toolbar">
                      <button className="save-region" onClick={detectRegion} disabled={detectingRegion}><Monitor size={14}/>{detectingRegion?"Detecting...":"Auto-detect with vision"}</button>
                      <button className="test-btn" onClick={capturePreview}><Monitor size={14}/>Capture screen for selection</button>
                      {canMarkComposer && (
                        <button className="save-region" onClick={() => { setMarkingComposer(true); setError(""); }}>
                          {calibration?.inputX != null ? "Composer marked" : "Mark composer position"}
                        </button>
                      )}
                      {preview && <button className="save-region" onClick={saveCalibration}>Save region</button>}
                    </div>
                    {desktopGuidance && <div className="platform-guidance">{desktopGuidance}</div>}
                    {preview ? (
                      <CalibrationPreview
                        preview={preview}
                        calibration={calibration}
                        markingComposer={markingComposer}
                        MIN_REGION_WIDTH={MIN_REGION_WIDTH}
                        MIN_REGION_HEIGHT={MIN_REGION_HEIGHT}
                        onPointerDown={e => markingComposer ? selectComposer(e) : selectRegion(e, true)}
                        onPointerMove={e => { if (!markingComposer && selectionStart) selectRegion(e, false) }}
                        onPointerUp={e => { if (!markingComposer) { selectRegion(e, false); setSelectionStart(null) } }}
                        onPointerCancel={() => setSelectionStart(null)}
                      />
                    ) : (
                      <div className="calibration-empty"><Monitor size={20}/><span>Click "Capture screen for selection" when ready.</span></div>
                    )}
                    {calibration && <div className="calibration-meta">{preview ? "Selection" : "Saved region"} · {calibration.width} × {calibration.height} px{calibration.width < MIN_REGION_WIDTH || calibration.height < MIN_REGION_HEIGHT ? ` (min ${MIN_REGION_WIDTH}×${MIN_REGION_HEIGHT})` : ''}</div>}
                    {error && <div className="inline-error">{error}</div>}
                  </>
                )}
                {tab==="Permissions" && (
                  <>
                    <h3>Permissions</h3>
                    <p className="subtext">DecoyMe needs screen capture and input automation to work. Grant permissions from this page.</p>
                    {checkingPermissions && <div className="checking-banner">Checking permissions...</div>}
                    {!checkingPermissions && permissions && (
                      <>
                        <div className="permission-section">
                          <h4>Platform</h4>
                          <div className="permission-grid">
                            <div className="permission-item">
                              <div className="permission-label">Operating System</div>
                              <div className={`permission-value ${permissions.platform.toLowerCase()}`}>{permissions.platform}</div>
                            </div>
                            {permissions.platform === "Linux" && (
                              <div className="permission-item">
                                <div className="permission-label">Display Server</div>
                                <div className={`permission-value ${permissions.wayland ? "wayland" : "x11"}`}>{permissions.wayland ? "Wayland" : "X11"}</div>
                              </div>
                            )}
                          </div>
                        </div>
                        <div className="permission-section">
                          <h4>Screen Capture</h4>
                          <div className="permission-grid">
                            <div className={`permission-item ${permissions.screen_capture.granted ? "granted" : "denied"}`}>
                              <div className="permission-label">Status</div>
                              <div className="permission-value">{permissions.screen_capture.granted ? "Granted" : "Not Granted"}</div>
                            </div>
                            <div className="permission-item">
                              <div className="permission-label">Required</div>
                              <div className="permission-value">{permissions.screen_capture.required ? "Yes" : "No"}</div>
                            </div>
                          </div>
                          <p className="permission-desc">{permissions.screen_capture.description}</p>
                          {permissions.screen_capture.settings_url && !permissions.screen_capture.granted && (
                            <button className="permission-btn" onClick={() => command("open_system_settings", { section: "screen_capture" }).catch(e => setError(String(e)))}>
                              Open Settings
                            </button>
                          )}
                        </div>
                        <div className="permission-section">
                          <h4>Input Automation</h4>
                          <div className="permission-grid">
                            <div className={`permission-item ${permissions.input_automation.granted ? "granted" : "denied"}`}>
                              <div className="permission-label">Status</div>
                              <div className="permission-value">{permissions.input_automation.granted ? "Granted" : "Not Granted"}</div>
                            </div>
                            <div className="permission-item">
                              <div className="permission-label">Required</div>
                              <div className="permission-value">{permissions.input_automation.required ? "Yes" : "No"}</div>
                            </div>
                          </div>
                          <p className="permission-desc">{permissions.input_automation.description}</p>
                          {permissions.input_automation.settings_url && !permissions.input_automation.granted && (
                            <button className="permission-btn" onClick={() => command("open_system_settings", { section: "input_automation" }).catch(e => setError(String(e)))}>
                              Open Settings
                            </button>
                          )}
                        </div>
                        {permissions.platform === "Linux" && permissions.wayland && (
                          <>
                            <div className="permission-section">
                              <h4>Wayland Requirements</h4>
                              <div className="permission-grid">
                                <div className={`permission-item ${permissions.pipewire_running ? "granted" : "denied"}`}>
                                  <div className="permission-label">PipeWire Running</div>
                                  <div className="permission-value">{permissions.pipewire_running ? "Yes" : "No"}</div>
                                </div>
                                <div className={`permission-item ${permissions.portal_available ? "granted" : "denied"}`}>
                                  <div className="permission-label">XDG Desktop Portal</div>
                                  <div className="permission-value">{permissions.portal_available ? "Available" : "Not Available"}</div>
                                </div>
                              </div>
                              <p className="permission-desc">Wayland screen capture requires PipeWire and XDG Desktop Portal. Most modern distributions include these by default.</p>
                              {!permissions.pipewire_running && (
                                <button className="permission-btn secondary" onClick={() => command("start_pipewire").catch(e => setError(String(e)))}>
                                  Start PipeWire
                                </button>
                              )}
                            </div>
                          </>
                        )}
                        <div className="permission-section">
                          <button className="permission-btn secondary" onClick={() => {
                            setCheckingPermissions(true);
                            command<PermissionStatus>("check_permissions").then(setPermissions).catch(e => setError(String(e))).finally(() => setCheckingPermissions(false));
                          }}>
                            Refresh Permissions
                          </button>
                        </div>
                      </>
                    )}
                  </>
                )}
                {tab==="Safety" && (
                  <>
                    <h3>Safety first</h3>
                    <p className="subtext">Sensitive or uncertain messages pause the session for you.</p>
                    <div className="setting-row"><div><b>Automatic sending</b><small>When enabled, DecoyMe sends replies after you start monitoring.</small></div><button className={`toggle ${config.autoSend?"on":""}`} aria-pressed={config.autoSend} onClick={()=>setConfig(current=>({...current,autoSend:!current.autoSend}))}><i/></button></div>
                    <div className="setting-row"><div><b>Emergency stop</b><small>{emergencyShortcut === "Unavailable" ? "No emergency shortcut could be registered." : `${emergencyShortcut} stops monitoring immediately.`}</small></div><span className={`toggle ${emergencyShortcut === "Unavailable" ? "" : "on"}`}><i/></span></div>
                    {humanAttention && <div className="human-alert"><ShieldCheck size={16}/><span><b>Paused for human attention</b><br/>{humanAttention}</span></div>}
                    <div className="safety-note"><ShieldCheck size={16}/><span><b>Automatic sending is off by default.</b><br/>Turn it on here, save, then start a session from the notch. Human-attention alerts always pause the session.</span></div>
                  </>
                )}
                {tab==="Activity" && (
                  <>
                    <h3>Recent activity</h3>
                    <p className="subtext">Sent replies and drafts from this session.</p>
                    {humanAttention && <div className="human-alert"><ShieldCheck size={16}/><span><b>Paused for human attention</b><br/>{humanAttention}</span></div>}
                    {monitorStatus && <div className="activity-status">{monitorStatus}</div>}
                    {suggestion && <div className="suggestion-card"><span>REPLY SUGGESTION</span><p>{suggestion.replyText}</p>{suggestion.detectedSenderText&&<small>Detected: "{suggestion.detectedSenderText}"</small>}<button onClick={()=>copySuggestion(suggestion.replyText)}>{copied?"Copied":"Copy reply"}</button><button className="dismiss-suggestion" onClick={()=>setSuggestion(null)}>Dismiss</button></div>}
                    {sentReplies.map((item,index)=><div className="suggestion-card" key={`${item.sentAt}-${index}`}><span>REPLY SENT</span><p>{item.replyText}</p><small>{new Date(item.sentAt).toLocaleTimeString()} · To: "{item.detectedSenderText}"</small></div>)}
                    {!suggestion && !sentReplies.length && <div className="empty-activity"><div><Monitor size={18}/></div><b>All quiet for now</b><span>{active?"Watching the selected region for changes.":"Start a session to watch the selected region."}</span></div>}
                  </>
                )}
              </motion.section>
            </AnimatePresence>
            <footer className="panel-footer"><span><span className="live-dot"/> LOCAL SETTINGS</span><button onClick={async()=>{try{if(native) await command("save_config",{config}); await closeMain();}catch(e){setError(String(e));}}}>Save & close <Check size={14}/></button></footer>
          </motion.main>
        )}
      </AnimatePresence>
    </div>
  );
}
export default App;