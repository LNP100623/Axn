(function () {
  'use strict';

  var MODULE_DIR = '/data/adb/modules/axn_lock';
  var DATA_DIR = '/data/adb/rotate_lock_right';
  var P = {
    GAMES_CONF: DATA_DIR + '/games.conf',
    DEFAULT_FPS: DATA_DIR + '/default_fps',
    FORCE_FPS: DATA_DIR + '/force_fps',
    FPS_MODE: DATA_DIR + '/fps_mode',
    CLOUD_GUARD_OFF: DATA_DIR + '/.cloud_guard_off',
    MANUAL_LOCK: DATA_DIR + '/manual_lock',
    LOCK_ENABLED: DATA_DIR + '/.lock_enabled',
    AUTO_RESOLUTION: DATA_DIR + '/.auto_resolution',
    KEEP_ORIENT_LOCK: DATA_DIR + '/.keep_orient_lock',
    DEBUG_FLAG: DATA_DIR + '/debug',
    ROTATE_LOG: DATA_DIR + '/rotate.log',
    LOCKD: MODULE_DIR + '/lockd',
    MODULE_PROP: MODULE_DIR + '/module.prop'
  };

  var DEFAULT_UPDATE_URL = 'https://raw.githubusercontent.com/LNP100623/Axn/main/update.json';
  var UPDATE_URLS = [
    'https://raw.githubusercontent.com/LNP100623/Axn/main/update.json',
    'https://cdn.jsdelivr.net/gh/LNP100623/Axn@main/update.json',
    'https://fastly.jsdelivr.net/gh/LNP100623/Axn@main/update.json',
    'https://gcore.jsdelivr.net/gh/LNP100623/Axn@main/update.json',
    'https://testingcf.jsdelivr.net/gh/LNP100623/Axn@main/update.json'
  ];

  var DIRECTION_NAMES = ['竖屏', '横屏', '反向竖屏', '反向横屏'];
  var DIRECTION_HINTS = ['充电口朝下，正常竖持', '充电口朝右，正常横持', '充电口朝上，倒着竖持', '充电口朝左，反向横持'];
  var GAMES_HEADER = '# 包名 方向(0=竖屏 1=横屏 2=反向竖屏 3=反向横屏) 档位(0=全局默认) userId(-1=所有用户)';
  var LOG_MAX_LINES = 1200;

  var ABOUT_AUTHOR = '李桑乂';
  var ABOUT_QQ_GROUP = 'https://qun.qq.com/universal-share/share?ac=1&authKey=vF6XC%2FhElvXDXUKWBo2FQ5%2BwiFfwjiWHzkVJQI6dFjcyFzS8UK%2FDBACkAAT%2Bo6SD&busi_data=eyJncm91cENvZGUiOiIyMzI1NTEyMzEiLCJ0b2tlbiI6Ik9HUTc5bStSVnQvNWpwblVSTDdqZlkrVm5Cb2grUHREZnd1UGZ2WlVYUkNSYUZFdVVySERVT0ZsUnN6VjNBRzMiLCJ1aW4iOiIyMTMzMjI5MTg1In0%3D&data=nHHwQ6sULeQZfR4kDSas6u5Kbns_KOKmNWEcefkLTpwHZEV_IGnAdfxPxomLd38xLy7Fh6VMhqwCJpsz3MP-8w&svctype=4&tempid=h5_group_info';
  var ABOUT_COOLAPK = 'https://www.coolapk.com/u/26391189';
  var ABOUT_TELEGRAM = 'https://t.me/+96nTjO8c5zQ4Mzg1';
  var ABOUT_GITHUB = 'https://github.com/LNP100623/Axn';

  var APPEARANCE_KEY = 'hyperaxn.appearance.v1';
  var DEFAULT_APPEARANCE = {
    themeMode: 'FollowSystem',
    glassAlpha: 0.58,
    blurEnabled: true,
    blurRadius: 24,
    barBlur: true,
    bgMode: 'None',
    bgImageUri: null
  };

  var ABOUT_AVATAR_SVG = '<svg viewBox="0 0 108 108" aria-hidden="true"><g transform="translate(54 54) scale(0.88) translate(-54 -54)"><path d="M37,38 h34 a12,12 0 0 1 12,12 v8 a12,12 0 0 1 -12,12 h-34 a12,12 0 0 1 -12,-12 v-8 a12,12 0 0 1 12,-12 z" fill="#ffffff"/><path d="M31,32.5 A26,26 0 0 1 62.5,24.5" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" fill="none"/><path d="M77,75.5 A26,26 0 0 1 45.5,83.5" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" fill="none"/><path d="M60,15.5 L69.8,26 L55.8,30.9 Z" fill="#ffffff"/><path d="M48,92.5 L38.2,82 L52.2,77.1 Z" fill="#ffffff"/></g></svg>';

  var cbSeq = 0;
  var hasKsu = typeof window.ksu !== 'undefined' && window.ksu !== null;

  function exec(command, options) {
    return new Promise(function (resolve, reject) {
      if (!hasKsu || typeof window.ksu.exec !== 'function') {
        reject(new Error('KSU WebUI bridge unavailable'));
        return;
      }
      var name = '__axn_exec_' + Date.now() + '_' + (++cbSeq);
      var done = false;
      window[name] = function (errno, stdout, stderr) {
        if (done) return;
        done = true;
        try { delete window[name]; } catch (e) { window[name] = undefined; }
        resolve({
          errno: (errno === null || typeof errno === 'undefined') ? -1 : Number(errno),
          stdout: stdout === null || typeof stdout === 'undefined' ? '' : String(stdout),
          stderr: stderr === null || typeof stderr === 'undefined' ? '' : String(stderr)
        });
      };
      try {
        window.ksu.exec(command, JSON.stringify(options || {}), name);
      } catch (e) {
        try { delete window[name]; } catch (e2) {}
        reject(e);
      }
    });
  }

  function toast(msg) {
    try {
      if (hasKsu && typeof window.ksu.toast === 'function') window.ksu.toast(String(msg));
    } catch (e) {}
  }

  function exitWebUi() {
    try {
      if (hasKsu && typeof window.ksu.exit === 'function') window.ksu.exit();
    } catch (e) {}
  }

  function sleep(ms) {
    return new Promise(function (r) { setTimeout(r, ms); });
  }

  function loadAppearance() {
    try {
      var raw = localStorage.getItem(APPEARANCE_KEY);
      if (raw) {
        var o = JSON.parse(raw);
        if (o && typeof o === 'object') {
          var a = {};
          for (var k in DEFAULT_APPEARANCE) a[k] = (typeof o[k] !== 'undefined' && o[k] !== null) ? o[k] : DEFAULT_APPEARANCE[k];
          if (a.themeMode !== 'FollowSystem' && a.themeMode !== 'Light' && a.themeMode !== 'Dark') a.themeMode = 'FollowSystem';
          if (a.bgMode !== 'None' && a.bgMode !== 'Gradient' && a.bgMode !== 'Image') a.bgMode = 'None';
          a.glassAlpha = Math.min(1, Math.max(0.3, Number(a.glassAlpha) || DEFAULT_APPEARANCE.glassAlpha));
          a.blurRadius = Math.min(40, Math.max(0, Number(a.blurRadius)));
          return a;
        }
      }
    } catch (e) {}
    return Object.assign({}, DEFAULT_APPEARANCE);
  }

  var appearance = loadAppearance();

  function saveAppearance() {
    try {
      localStorage.setItem(APPEARANCE_KEY, JSON.stringify(appearance));
      return true;
    } catch (e) {
      return false;
    }
  }

  function defaultState() {
    return {
      installed: false,
      version: null,
      lockdRunning: false,
      watchdogRunning: false,
      lockEnabled: false,
      keepOrientLock: false,
      debug: false,
      defaultFps: 0,
      forceFps: 0,
      fpsDiehot: false,
      cloudGuard: true,
      supportedFps: [],
      games: [],
      lockedPkg: null,
      rotation: null,
      refreshRate: null,
      lockdUptime: null
    };
  }

  var S = {
    root: 'unknown',
    state: defaultState(),
    device: null,
    loading: true,
    apps: null,
    appsLoading: false,
    exporting: false,
    uninstalling: false,
    logLines: [],
    logBusy: false,
    logReloading: false,
    moduleProps: null,
    systemDark: null
  };

  var tab = 'home';
  var showAbout = false;
  var appsUi = { filter: 'User', query: '', editing: null };
  var uninstallRemain = 15;
  var uninstallTimer = null;
  var snackTimer = null;
  var gamesQueue = Promise.resolve();
  var versionCheckBusy = false;

  var U = {
    phase: 'checking',
    info: null,
    localVer: '',
    localCode: 0,
    error: ''
  };

  function esc(s) {
    return String(s === null || typeof s === 'undefined' ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function toIntOrNull(v) {
    if (typeof v === 'number' && isFinite(v)) return Math.trunc(v);
    if (typeof v !== 'string') return null;
    var s = v.trim();
    if (!/^[+-]?\d+$/.test(s)) return null;
    var n = parseInt(s, 10);
    return isNaN(n) ? null : n;
  }

  function cmpLabel(a, b) {
    var x = String(a || '').toLowerCase();
    var y = String(b || '').toLowerCase();
    if (x < y) return -1;
    if (x > y) return 1;
    return 0;
  }

  function showMessage(msg) {
    var el = document.getElementById('snackbar');
    if (!el) return;
    el.textContent = String(msg);
    el.hidden = false;
    el.classList.remove('show');
    void el.offsetWidth;
    el.classList.add('show');
    clearTimeout(snackTimer);
    snackTimer = setTimeout(function () {
      el.classList.remove('show');
      setTimeout(function () {
        if (!el.classList.contains('show')) el.hidden = true;
      }, 240);
    }, 3200);
  }

  function applyAppearance() {
    var dark;
    if (appearance.themeMode === 'Dark') dark = true;
    else if (appearance.themeMode === 'Light') dark = false;
    else if (S.systemDark !== null) dark = S.systemDark;
    else dark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;

    document.body.classList.toggle('theme-dark', dark);
    document.body.classList.toggle('theme-light', !dark);

    var alpha = Math.min(0.92, Math.max(0.25, Number(appearance.glassAlpha) * 0.85));
    document.documentElement.style.setProperty('--card-alpha', alpha.toFixed(3));
    document.documentElement.style.setProperty('--glass-alpha', String(appearance.glassAlpha));

    var solid = document.getElementById('bgSolid');
    var grad = document.getElementById('bgGradient');
    var img = document.getElementById('bgImage');
    var veil = document.getElementById('bgVeil');
    if (!solid || !grad || !img || !veil) return;

    solid.style.display = 'block';
    grad.style.display = 'none';
    img.style.display = 'none';
    veil.style.display = 'none';
    grad.style.filter = '';
    grad.style.transform = '';
    img.style.filter = '';
    img.style.transform = '';

    var blur = appearance.blurEnabled ? Number(appearance.blurRadius) : 0;
    if (appearance.bgMode === 'Gradient') {
      solid.style.display = 'none';
      grad.style.display = 'block';
      if (blur > 0) {
        grad.style.filter = 'blur(' + blur + 'px)';
        grad.style.transform = 'scale(1.12)';
      }
    } else if (appearance.bgMode === 'Image' && appearance.bgImageUri) {
      solid.style.display = 'none';
      img.style.display = 'block';
      if (img.getAttribute('src') !== appearance.bgImageUri) img.src = appearance.bgImageUri;
      if (blur > 0) {
        img.style.filter = 'blur(' + blur + 'px)';
        img.style.transform = 'scale(1.12)';
      }
    }

    if (appearance.bgMode !== 'None') {
      var raw = Math.min(1, Math.max(0, 1 - Number(appearance.glassAlpha)));
      var a = dark ? raw : raw * 0.42;
      var topA = Math.max(0, a - 0.1);
      var rgb = dark ? '0,0,0' : '254,255,255';
      veil.style.display = 'block';
      veil.style.background = 'linear-gradient(to bottom, rgba(' + rgb + ',' + topA.toFixed(3) + '), rgba(' + rgb + ',' + a.toFixed(3) + '))';
    }

    var nav = document.getElementById('nav');
    if (nav) {
      nav.classList.toggle('no-blur', !appearance.barBlur);
      if (appearance.barBlur) {
        nav.style.backgroundColor = '';
      } else {
        nav.style.backgroundColor = '';
      }
    }
  }

  async function loadSystemDark() {
    try {
      var r = await exec('cmd uimode night 2>/dev/null');
      var m = (r.stdout || '').match(/Night mode:\s*(yes|no|auto)/i);
      if (m) {
        var v = m[1].toLowerCase();
        if (v === 'yes') S.systemDark = true;
        else if (v === 'no') S.systemDark = false;
        else S.systemDark = null;
      }
    } catch (e) {}
    applyAppearance();
  }

  async function readPropFile(path) {
    var props = {};
    try {
      var r = await exec("cat '" + path + "' 2>/dev/null");
      var lines = (r.stdout || '').split('\n');
      for (var i = 0; i < lines.length; i++) {
        var line = lines[i];
        var idx = line.indexOf('=');
        if (idx > 0) props[line.slice(0, idx).trim()] = line.slice(idx + 1).trim();
      }
    } catch (e) {}
    return props;
  }

  async function readModuleProp() {
    return readPropFile(P.MODULE_PROP);
  }

  function parseVersionCode(ver) {
    var m = String(ver || '').match(/(\d+)(?:\.(\d+))?(?:\.(\d+))?/);
    if (!m) return 0;
    var a = parseInt(m[1], 10) || 0;
    var b = parseInt(m[2] || '0', 10) || 0;
    var c = parseInt(m[3] || '0', 10) || 0;
    return a * 10000 + b * 100 + c;
  }

  function parseSectionMap(raw) {
    var sec = {};
    var cur = '';
    var buf = [];
    var lines = String(raw || '').split('\n');
    for (var i = 0; i < lines.length; i++) {
      var line = lines[i];
      if (line.length > 4 && line.slice(0, 2) === '==' && line.slice(-2) === '==') {
        if (cur) sec[cur] = buf.join('\n').trim();
        cur = line.slice(2, -2);
        buf = [];
      } else if (cur) {
        buf.push(line);
      }
    }
    if (cur) sec[cur] = buf.join('\n').trim();
    return sec;
  }

  function parseGames(text) {
    var out = [];
    var lines = String(text || '').split('\n');
    for (var i = 0; i < lines.length; i++) {
      var raw = lines[i].trim();
      if (!raw || raw.charAt(0) === '#') continue;
      var body = raw.split('#')[0].trim();
      var f = body.split(/\s+/);
      if (f.length < 2) continue;
      var dir = toIntOrNull(f[1]);
      if (dir === null) continue;
      var dirOk = (dir >= 0 && dir <= 3) ? dir : 1;
      var fps = f.length > 2 ? toIntOrNull(f[2]) : null;
      var uid = f.length > 3 ? toIntOrNull(f[3]) : null;
      out.push({ pkg: f[0], direction: dirOk, fps: fps === null ? 0 : fps, userId: uid === null ? -1 : uid });
    }
    return out;
  }

  async function loadGames() {
    var r = await exec("cat '" + P.GAMES_CONF + "' 2>/dev/null");
    return parseGames(r.stdout || '');
  }

  async function b64Bytes(bytes) {
    var bin = '';
    var step = 0x8000;
    for (var i = 0; i < bytes.length; i += step) {
      bin += String.fromCharCode.apply(null, bytes.subarray(i, i + step));
    }
    return btoa(bin);
  }

  async function writeTextAtomic(path, content) {
    var bytes = new TextEncoder().encode(String(content));
    var tmp = path + '.tmp.' + Date.now() + '.' + Math.floor(Math.random() * 1000000);
    var chunk = 24 * 1024;
    if (bytes.length === 0) {
      var r0 = await exec(": > '" + tmp + "'");
      if (r0.errno !== 0) return false;
    }
    var first = true;
    for (var off = 0; off < bytes.length; off += chunk) {
      var b64 = await b64Bytes(bytes.subarray(off, Math.min(off + chunk, bytes.length)));
      var op = first ? '>' : '>>';
      var r = await exec("echo '" + b64 + "' | base64 -d " + op + " '" + tmp + "'");
      if (r.errno !== 0) {
        await exec("rm -f '" + tmp + "'");
        return false;
      }
      first = false;
    }
    var mv = await exec("mv -f '" + tmp + "' '" + path + "'");
    if (mv.errno !== 0) {
      await exec("rm -f '" + tmp + "'");
      return false;
    }
    var chk = await exec("test -s '" + path + "'");
    return chk.errno === 0;
  }

  async function saveGames(list) {
    var body = GAMES_HEADER + '\n';
    for (var i = 0; i < list.length; i++) {
      body += list[i].pkg + ' ' + list[i].direction + ' ' + list[i].fps + ' ' + list[i].userId + '\n';
    }
    return writeTextAtomic(P.GAMES_CONF, body);
  }

  function configFor(games, pkg, uid) {
    var i;
    for (i = 0; i < games.length; i++) {
      if (games[i].pkg === pkg && games[i].userId === uid) return games[i];
    }
    for (i = 0; i < games.length; i++) {
      if (games[i].pkg === pkg && games[i].userId < 0) return games[i];
    }
    return null;
  }

  async function loadDeviceInfo() {
    var script =
      'echo ==BRAND==; getprop ro.product.brand; ' +
      'echo ==MARKET==; getprop ro.product.marketname; ' +
      'echo ==DEVICE==; getprop ro.product.device; ' +
      'echo ==MODEL==; getprop ro.product.model; ' +
      'echo ==MIUI==; getprop ro.miui.ui.version.name; ' +
      'echo ==INCR==; getprop ro.build.version.incremental; ' +
      'echo ==REL==; getprop ro.build.version.release; ' +
      'echo ==SDK==; getprop ro.build.version.sdk; ' +
      'echo ==KERNEL==; uname -r; ' +
      'echo ==SOC==; getprop ro.soc.model; ' +
      'echo ==ABI==; getprop ro.product.cpu.abi; ' +
      'echo ==ID==; id 2>/dev/null; ' +
      "echo ==FAMILY==; (getprop ro.miui.ui.version.name; getprop ro.build.version.incremental; " +
      "getprop ro.product.brand; getprop ro.product.manufacturer) 2>/dev/null | tr '\\n' ' '";
    var out = '';
    try { out = (await exec(script)).stdout || ''; } catch (e) { out = ''; }
    var sec = parseSectionMap(out);
    var g = function (k) { return (sec[k] || '').trim(); };
    var miui = g('MIUI');
    var incr = g('INCR');
    var rom = '';
    if (miui && miui.charAt(0) === 'V') rom = 'HyperOS ' + incr;
    else if (miui) rom = 'MIUI ' + miui + ' / ' + incr;
    else if (incr) rom = incr;
    var rel = g('REL');
    var android = rel ? ('Android ' + rel) : '';
    var fr = g('FAMILY');
    var fl = fr.toLowerCase();
    var family;
    if (fl.indexOf('miui') >= 0 || fl.indexOf('hyperos') >= 0 || fl.indexOf('xiaomi') >= 0 || fl.indexOf('redmi') >= 0) family = 'Xiaomi/HyperOS';
    else if (fl.indexOf('oplus') >= 0 || fl.indexOf('coloros') >= 0 || fl.indexOf('realme') >= 0 || fl.indexOf('oppo') >= 0) family = 'OPPO/ColorOS';
    else if (fl.indexOf('vivo') >= 0 || fl.indexOf('iqoo') >= 0) family = 'vivo/OriginOS';
    else if (fl.indexOf('samsung') >= 0) family = 'Samsung/OneUI';
    else if (fl.indexOf('honor') >= 0 || fl.indexOf('harmony') >= 0) family = 'Huawei/HarmonyOS';
    else family = 'AOSP';
    return {
      brand: g('BRAND'),
      marketName: g('MARKET'),
      device: g('DEVICE'),
      model: g('MODEL'),
      rom: rom,
      android: android,
      sdk: g('SDK'),
      kernel: g('KERNEL'),
      soc: g('SOC'),
      abi: g('ABI'),
      rooted: g('ID').indexOf('uid=0') >= 0,
      romFamily: family
    };
  }

  function deviceAsReport(dev) {
    var d = dev || {};
    var lines = [];
    lines.push('设备：' + (d.brand || '?') + ' ' + (d.marketName || d.model || '?'));
    lines.push('代号：' + (d.device || '?') + '（型号 ' + (d.model || '?') + '）');
    lines.push('系统：' + (d.rom || '?'));
    lines.push('安卓：' + (d.android || '?') + '（SDK ' + (d.sdk || '?') + '）');
    lines.push('平台：' + (d.soc || '?') + ' / ' + (d.abi || '?'));
    lines.push('内核：' + (d.kernel || '?'));
    lines.push('ROM 家族：' + (d.romFamily || '?'));
    lines.push('Root：' + (d.rooted ? '是' : '否'));
    return lines.join('\n');
  }

  async function loadModuleState() {
    var script =
      'echo ==INSTALLED==; test -d ' + MODULE_DIR + ' && echo yes; ' +
      "echo ==VERSION==; grep -m1 '^version=' " + P.MODULE_PROP + ' 2>/dev/null | cut -d= -f2; ' +
      'echo ==LOCKD==; pgrep -x lockd; ' +
      'echo ==SUP==; pgrep -x lockd-sup; ' +
      "echo ==UPTIME==; ps -o etime= -p $(pgrep -x lockd 2>/dev/null) 2>/dev/null | tr -d ' '; " +
      'echo ==LOCK==; test -f ' + P.LOCK_ENABLED + ' && echo yes; ' +
      'echo ==KEEP==; test -f ' + P.KEEP_ORIENT_LOCK + ' && echo yes; ' +
      'echo ==DEBUG==; test -f ' + P.DEBUG_FLAG + ' && echo yes; ' +
      'echo ==FPS==; test ! -e ' + P.DEFAULT_FPS + ' || cat ' + P.DEFAULT_FPS + '; ' +
      'echo ==FORCE_FPS==; test ! -e ' + P.FORCE_FPS + ' || cat ' + P.FORCE_FPS + '; ' +
      'echo ==FPS_MODE==; test ! -e ' + P.FPS_MODE + ' || cat ' + P.FPS_MODE + '; ' +
      'echo ==CLOUD_OFF==; test -f ' + P.CLOUD_GUARD_OFF + ' && echo yes; ' +
      // SurfaceFlinger 只 dump 一次：原来一次刷新要拉起 3 次全量 dumpsys SF。
      'SF=$(dumpsys SurfaceFlinger 2>/dev/null); ' +
      "echo ==SFACTIVE==; printf '%s\\n' \"$SF\" | grep -m1 -oE 'activeMode=\\{id=[0-9]+|activeModeId=[0-9]+'; " +
      "echo ==SFMODES==; printf '%s\\n' \"$SF\" | grep -E 'vsyncRate=|refreshRate=' | head -40; " +
      "echo ==ROT==; dumpsys window displays 2>/dev/null | grep -m1 -o 'mCurrentRotation=ROTATION_[0-9]*'; " +
      "echo ==LOCKED==; tail -n 200 " + P.ROTATE_LOG + " 2>/dev/null | grep -aE 'locked:|unlocked' | tail -1; " +
      'echo ==GAMES==; test ! -e ' + P.GAMES_CONF + ' || cat ' + P.GAMES_CONF;

    var raw = '';
    try { raw = (await exec(script)).stdout || ''; } catch (e) { raw = ''; }
    var sec = parseSectionMap(raw);
    var st = defaultState();

    st.installed = sec.INSTALLED === 'yes';
    st.version = (sec.VERSION && sec.VERSION.trim()) ? sec.VERSION.trim() : null;
    st.lockdRunning = !!(sec.LOCKD && sec.LOCKD.trim());
    st.watchdogRunning = !!(sec.SUP && sec.SUP.trim());
    st.lockEnabled = sec.LOCK === 'yes';
    st.keepOrientLock = sec.KEEP === 'yes';
    st.debug = sec.DEBUG === 'yes';
    var df = toIntOrNull((sec.FPS || '').trim());
    st.defaultFps = df === null ? 0 : df;
    var ff = toIntOrNull((sec.FORCE_FPS || '').trim());
    st.forceFps = ff === null ? 0 : ff;
    st.fpsDiehot = (sec.FPS_MODE || '').trim() === 'diehot';
    st.cloudGuard = sec.CLOUD_OFF !== 'yes';

    var sfModes = parseSfModes((sec.SFMODES || '') + '\n' + (sec.SFACTIVE || ''));
    var sup = [];
    var supSeen = {};
    for (var i = 0; i < sfModes.length; i++) {
      var f = Math.round(sfModes[i].rate);
      if (f > 0 && !supSeen[f]) { supSeen[f] = true; sup.push(f); }
    }
    st.supportedFps = sup;

    st.games = parseGames(sec.GAMES || '');

    var lastEvent = (sec.LOCKED || '').trim();
    if (lastEvent.indexOf('unlocked') >= 0) st.lockedPkg = null;
    else if (lastEvent.indexOf('locked:') >= 0) {
      var after = lastEvent.split('locked:')[1] || '';
      var pkg = after.split(' ')[0];
      pkg = pkg ? pkg.trim() : '';
      st.lockedPkg = pkg || null;
    } else st.lockedPkg = null;

    var rot = (sec.ROT || '').trim();
    if (rot.indexOf('=') >= 0) {
      rot = rot.split('=').slice(1).join('=').trim();
      if (rot) st.rotation = rot;
    }
    var activeId = parseSfActiveId(sec.SFACTIVE || '');
    if (activeId !== null) {
      for (var q = 0; q < sfModes.length; q++) {
        if (sfModes[q].id === activeId) { st.refreshRate = String(sfModes[q].rate); break; }
      }
    }
    var up = (sec.UPTIME || '').trim();
    st.lockdUptime = up || null;
    return st;
  }

  function rotationText(rot) {
    switch (rot) {
      case 'ROTATION_0': return '竖屏';
      case 'ROTATION_90': return '横屏（充电口朝右）';
      case 'ROTATION_180': return '竖屏（倒置）';
      case 'ROTATION_270': return '横屏（充电口朝左）';
      default: return '未知';
    }
  }

  function fmtRate(raw) {
    var n = parseFloat(raw);
    if (!isFinite(n)) return String(raw);
    if (n % 1 === 0) return Math.trunc(n) + ' Hz';
    return n.toFixed(1) + ' Hz';
  }

  // 解析 `dumpsys SurfaceFlinger` 的档位行，兼容两代格式：
  //   Android 14+：{id=0, hwcId=0, ..., vsyncRate=120.00, ...}
  //   Android 13 ：{id=0, hwcId=0, resolution=1080x2400, refreshRate=120.00, dpi=.., group=0}
  // 旧版只认 vsyncRate=，在 Android 13（如 xaga）上整段解析为空。
  function parseSfModes(text) {
    var out = [];
    var lines = String(text || '').split('\n');
    for (var i = 0; i < lines.length; i++) {
      var l = lines[i];
      var rateKey = null;
      if (l.indexOf('vsyncRate=') >= 0 && l.indexOf('id=') >= 0) rateKey = 'vsyncRate=';
      else if (l.indexOf('refreshRate=') >= 0 && l.indexOf('hwcId=') >= 0) rateKey = 'refreshRate=';
      if (!rateKey) continue;
      var mi = l.match(/\bid=(\d+)/);
      if (!mi) continue;
      var rest = l.split(rateKey)[1] || '';
      var mr = rest.match(/^\s*([0-9.]+)/);
      if (!mr) continue;
      var id = parseInt(mi[1], 10);
      var rate = parseFloat(mr[1]);
      if (isNaN(id) || !isFinite(rate)) continue;
      var dup = false;
      for (var k = 0; k < out.length; k++) if (out[k].id === id && out[k].rate === rate) { dup = true; break; }
      if (!dup) out.push({ id: id, rate: rate });
    }
    out.sort(function (a, b) { return b.rate - a.rate; });
    return out;
  }

  // 当前生效的 display mode id：
  //   Android 14+：activeMode={id=N, ...}
  //   Android 13 ：activeModeId=N
  function parseSfActiveId(text) {
    var lines = String(text || '').split('\n');
    for (var i = 0; i < lines.length; i++) {
      var m = lines[i].match(/activeMode=\{id=(\d+)/) || lines[i].match(/activeModeId=(\d+)/);
      if (m) return parseInt(m[1], 10);
    }
    return null;
  }

  function shortPkg(pkg) {
    return pkg.length <= 28 ? pkg : pkg.slice(0, 25) + '…';
  }

  function topbar(title, opts) {
    opts = opts || {};
    var nav = opts.nav ? '<button class="text-btn topbar-nav" data-action="' + esc(opts.navAction || '') + '">' + esc(opts.nav) + '</button>' : '';
    var action = opts.action ? '<button class="text-btn topbar-action" id="' + esc(opts.actionId || '') + '" data-action="' + esc(opts.actionAction || '') + '">' + esc(opts.action) + '</button>' : '';
    return '<header class="topbar">' + nav + '<h1 class="topbar-title">' + esc(title) + '</h1>' + action + '</header>';
  }

  function toggleRow(title, summary, checked, action) {
    return '<div class="row"><div class="row-main"><div class="t-title">' + esc(title) + '</div><div class="t-summary">' + esc(summary) + '</div></div>' +
      '<button class="switch ' + (checked ? 'on' : '') + '" role="switch" aria-checked="' + (checked ? 'true' : 'false') + '" aria-label="' + esc(title) + '" data-action="' + esc(action) + '"></button></div>';
  }

  function statusRow(label, value) {
    return '<div class="status-row"><span class="label">' + esc(label) + '</span><span class="value">' + esc(value) + '</span></div>';
  }

  function infoLine(label, value) {
    return '<div class="info-line"><span class="info-label">' + esc(label) + '</span><span class="info-value">' + esc(value) + '</span></div>';
  }

  function deviceCardHtml(dev) {
    if (!dev) return '';
    var title = [dev.brand, dev.marketName || dev.model].filter(function (x) { return !!x; }).join(' ');
    var andParts = [];
    if (dev.android) andParts.push(dev.android);
    if (dev.sdk) andParts.push('SDK ' + dev.sdk);
    var andVal = andParts.join(' · ') || '—';
    var codeParts = [dev.device, dev.model].filter(function (x) { return !!x; });
    var codeVal = codeParts.length ? codeParts.join('（') + (codeParts.length > 1 ? '）' : '') : '—';
    var platVal = [dev.soc, dev.abi].filter(function (x) { return !!x; }).join(' / ') || '—';
    var h = '<div class="card device-card"><div class="device-inner">';
    h += '<div class="device-head"><span class="t-title">' + esc(title || '设备信息') + '</span>' + (dev.rooted ? '<span class="root-badge">ROOT</span>' : '') + '</div>';
    h += infoLine('系统', dev.rom || '—');
    h += infoLine('安卓', andVal);
    h += infoLine('代号', codeVal);
    h += infoLine('平台', platVal);
    if (dev.romFamily && dev.romFamily !== 'AOSP') h += infoLine('适配', dev.romFamily);
    h += '</div></div>';
    return h;
  }

  function rootWarningHtml() {
    var denied = S.root === 'denied';
    return '<div class="card root-warning"><div class="warn-title">' + (denied ? 'root 未授权' : '正在检测 root 权限') + '</div>' +
      '<div class="warn-text">请在 KernelSU 管理器中允许使用 root，否则所有开关都无法生效。</div></div>';
  }

  function gameRowHtml(g) {
    var dirText = DIRECTION_NAMES[g.direction] || '未知';
    var fpsText = g.fps > 0 ? (g.fps + 'Hz') : '跟随全局';
    var userText = g.userId === 0 ? '主空间' : (g.userId > 0 ? ('分身 ' + g.userId) : '全部用户');
    return '<div class="card"><div class="row"><div class="row-main"><div class="t-title">' + esc(g.pkg) + '</div>' +
      '<div class="t-summary">' + esc(dirText + ' · ' + fpsText + ' · ' + userText) + '</div></div></div></div>';
  }

  function homeHtml() {
    var st = S.state;
    var h = topbar('Hyper Axn');
    h += '<div class="scroll">';
    if (S.root !== 'granted') h += rootWarningHtml();
    h += deviceCardHtml(S.device);

    h += '<div class="group-title">总开关</div>';
    h += '<div class="card">' + toggleRow('方向锁定', st.lockEnabled ? '已启用：进游戏自动锁横屏' : '已关闭', !!st.lockEnabled, 'toggle-lock') + '</div>';

    h += '<div class="group-title">行为</div>';
    h += '<div class="card">' + toggleRow('退出游戏后保持方向锁定', '开启后退出游戏自动关闭自动旋转，手机不会随手一晃就转屏', !!st.keepOrientLock, 'toggle-keep') + '</div>';

    h += '<div class="group-title">运行状态</div>';
    h += '<div class="card">';
    h += statusRow('模块', st.installed ? (st.version || '已安装') : '未安装');
    h += statusRow('守护进程', st.lockdRunning ? '运行中' : '已停止');
    if (st.lockdRunning) h += statusRow('看门狗', st.watchdogRunning ? '运行中（挂了自动拉起）' : '未运行（旧版本）');
    if (st.lockdUptime) h += statusRow('已运行', st.lockdUptime);
    h += statusRow('当前锁定', st.lockedPkg ? shortPkg(st.lockedPkg) : '未锁定');
    h += statusRow('屏幕方向', rotationText(st.rotation));
    h += statusRow('刷新率', st.refreshRate ? fmtRate(st.refreshRate) : '未知');
    h += statusRow('全局档位', st.defaultFps > 0 ? (st.defaultFps + ' Hz') : '跟随系统');
    if (st.installed) {
      h += '<div class="status-actions"><button class="text-btn" data-action="refresh-home">刷新</button><button class="text-btn" data-action="restart-lockd">重启守护</button></div>';
    }
    h += '</div>';

    h += '<div class="group-title">强锁帧率</div>';
    h += '<div class="card">' + toggleRow('强制锁帧',
      st.forceFps > 0 ? ('已开启：硬锁显示模式 + 写入系统刷新率设置，被改低/重置会立刻压回 ' + st.forceFps + ' Hz') : '关闭时不干预刷新率（游戏内仍按各自配置锁）',
      st.forceFps > 0, 'toggle-force-fps') + '</div>';

    if (st.forceFps > 0) {
      var opts = (st.supportedFps && st.supportedFps.length > 0) ? st.supportedFps : [120, 90, 60];
      h += '<div class="card"><div class="fps-chooser">';
      for (var i = 0; i < opts.length; i++) {
        var f = opts[i];
        h += '<button class="fps-opt ' + (f === st.forceFps ? 'active' : '') + '" data-action="set-force-fps" data-fps="' + f + '">' + f + '</button>';
      }
      h += '</div></div>';
      h += '<div class="card">' + toggleRow('烫死机主不掉帧',
        st.fpsDiehot ? '不管温度与系统降频，每 1.2 秒无条件重压一次，并定期回读核验' : '正常：每 4 秒重压一次 + 被改低/60 秒核验压回',
        !!st.fpsDiehot, 'toggle-diehot') + '</div>';
    }
    if (st.installed) {
      h += '<div class="card">' + toggleRow('小米云控压制',
        st.cloudGuard ? '强锁/游戏锁帧生效时冻结 Joyose 云控限帧；关闭或卸载自动恢复' : '已关闭：不冻结 Joyose，仅靠 1035/刷新率设置硬锁',
        !!st.cloudGuard, 'toggle-cloud-guard') + '</div>';
    }

    if (st.games && st.games.length > 0) {
      h += '<div class="group-title">已配置游戏（' + st.games.length + '）</div>';
      for (var j = 0; j < st.games.length; j++) h += gameRowHtml(st.games[j]);
    }

    h += '<div class="group-title">调试</div>';
    h += '<div class="card">' + toggleRow('详细日志', '记录每条命令的执行结果，排查问题时开启', !!st.debug, 'toggle-debug') + '</div>';

    h += '</div>';
    return h;
  }

  function getPmApi() {
    try {
      if (hasKsu && typeof window.ksu.pm === 'function') {
        var p = window.ksu.pm();
        if (p && typeof p.listPackages === 'function' && typeof p.getPackagesInfo === 'function') {
          return {
            list: function (t) { return JSON.parse(p.listPackages(t)); },
            info: function (arr) { return JSON.parse(p.getPackagesInfo(JSON.stringify(arr))); }
          };
        }
      }
      if (hasKsu && typeof window.ksu.listPackages === 'function' && typeof window.ksu.getPackagesInfo === 'function') {
        return {
          list: function (t) { return JSON.parse(window.ksu.listPackages(t)); },
          info: function (arr) { return JSON.parse(window.ksu.getPackagesInfo(JSON.stringify(arr))); }
        };
      }
    } catch (e) {}
    return null;
  }

  function parsePkgList(text) {
    var out = [];
    var lines = String(text || '').split('\n');
    for (var i = 0; i < lines.length; i++) {
      var t = lines[i].trim();
      if (t.indexOf('package:') === 0) out.push(t.slice(8).trim());
    }
    return out;
  }

  async function listCloneUsers() {
    var out = [];
    try {
      var r = await exec('pm list users 2>/dev/null');
      var re = /UserInfo\{(\d+):([^:]*):/g;
      var m;
      while ((m = re.exec(r.stdout || '')) !== null) {
        var uid = parseInt(m[1], 10);
        if (!isNaN(uid) && uid !== 0) out.push({ uid: uid, name: (m[2] || '').trim() });
      }
    } catch (e) {}
    return out;
  }

  async function addShellCloneApps(entries, seen, labelByPkg, cloneUsers, canIcon) {
    for (var i = 0; i < cloneUsers.length; i++) {
      var cu = cloneUsers[i];
      var r;
      try { r = await exec('pm list packages -3 --user ' + cu.uid + ' 2>/dev/null'); } catch (e) { continue; }
      var userLabel = cu.name || ('用户 ' + cu.uid);
      var pkgs = parsePkgList(r.stdout);
      for (var j = 0; j < pkgs.length; j++) {
        var pkg = pkgs[j];
        var key = pkg + '@' + cu.uid;
        if (seen[key]) continue;
        seen[key] = true;
        entries.push({ pkg: pkg, label: labelByPkg[pkg] || pkg, system: false, userId: cu.uid, userLabel: userLabel, icon: canIcon });
      }
    }
  }

  async function fetchInstalledApps() {
    var pmApi = getPmApi();
    var cloneUsers = await listCloneUsers();

    var launchable = null;
    try {
      var rl = await exec('cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER 2>/dev/null');
      var set = {};
      var lines = (rl.stdout || '').split('\n');
      for (var i = 0; i < lines.length; i++) {
        var m = lines[i].match(/(?:^|\s)([A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z0-9_]+)+)\/\S+/);
        if (m) set[m[1]] = true;
      }
      if (Object.keys(set).length > 0) launchable = set;
    } catch (e) {}

    var entries = [];
    var seen = {};
    var labelByPkg = {};

    if (pmApi) {
      var pkgs = [];
      try { pkgs = pmApi.list('all'); } catch (e) { pkgs = []; }
      if (Array.isArray(pkgs) && pkgs.length > 0) {
        var infos = [];
        try { infos = pmApi.info(pkgs); } catch (e) { infos = []; }
        var mainAll = [];
        var cloneFromPm = [];
        for (var k = 0; k < (infos || []).length; k++) {
          var info = infos[k];
          if (!info || info.error || !info.packageName) continue;
          var pkg = String(info.packageName);
          var uid = (typeof info.userId === 'number') ? info.userId : 0;
          if (uid !== 0 && info.isSystem) continue;
          var label = info.appLabel ? String(info.appLabel) : pkg;
          if (uid === 0 || !labelByPkg[pkg]) labelByPkg[pkg] = label;
          var cu = null;
          for (var c = 0; c < cloneUsers.length; c++) if (cloneUsers[c].uid === uid) { cu = cloneUsers[c]; break; }
          var userLabel = uid === 0 ? '主空间' : ((cu && cu.name) ? cu.name : ('用户 ' + uid));
          var entry = { pkg: pkg, label: label, system: !!info.isSystem, userId: uid, userLabel: userLabel, icon: true };
          if (uid === 0) mainAll.push(entry);
          else {
            var key = pkg + '@' + uid;
            if (seen[key]) continue;
            seen[key] = true;
            cloneFromPm.push(entry);
          }
        }
        var main = mainAll;
        if (launchable) {
          var filtered = mainAll.filter(function (e) { return !!launchable[e.pkg]; });
          if (filtered.length > 0) main = filtered;
        }
        main.sort(function (a, b) {
          return ((a.system ? 1 : 0) - (b.system ? 1 : 0)) || cmpLabel(a.label, b.label);
        });
        for (var mi = 0; mi < main.length; mi++) {
          var mkey = main[mi].pkg + '@0';
          if (!seen[mkey]) { seen[mkey] = true; entries.push(main[mi]); }
        }
        for (var ci = 0; ci < cloneFromPm.length; ci++) entries.push(cloneFromPm[ci]);
        await addShellCloneApps(entries, seen, labelByPkg, cloneUsers, true);
        return {
          apps: entries,
          problem: entries.length === 0 ? '读不到应用列表，可能缺少 QUERY_ALL_PACKAGES 权限' : null
        };
      }
    }

    var userPkgs = parsePkgList((await exec('pm list packages -3 2>/dev/null')).stdout);
    var sysPkgs = parsePkgList((await exec('pm list packages -s 2>/dev/null')).stdout);
    var mainShell = [];
    function pushPkg(pkg, system) {
      if (!pkg) return;
      if (launchable && !launchable[pkg]) return;
      var key = pkg + '@0';
      if (seen[key]) return;
      seen[key] = true;
      labelByPkg[pkg] = pkg;
      mainShell.push({ pkg: pkg, label: pkg, system: system, userId: 0, userLabel: '主空间', icon: false });
    }
    userPkgs.forEach(function (p) { pushPkg(p, false); });
    sysPkgs.forEach(function (p) { pushPkg(p, true); });
    if (mainShell.length === 0 && launchable) {
      var addAll = function (p, system) {
        var key = p + '@0';
        if (seen[key]) return;
        seen[key] = true;
        mainShell.push({ pkg: p, label: p, system: system, userId: 0, userLabel: '主空间', icon: false });
      };
      userPkgs.forEach(function (p) { addAll(p, false); });
      sysPkgs.forEach(function (p) { addAll(p, true); });
    }
    mainShell.sort(function (a, b) {
      return ((a.system ? 1 : 0) - (b.system ? 1 : 0)) || cmpLabel(a.label, b.label);
    });
    for (var s = 0; s < mainShell.length; s++) entries.push(mainShell[s]);
    await addShellCloneApps(entries, seen, labelByPkg, cloneUsers, false);
    return {
      apps: entries,
      problem: entries.length === 0 ? '读不到应用列表，可能缺少 QUERY_ALL_PACKAGES 权限' : null
    };
  }

  function appEntryOf(pkg, uid) {
    var list = (S.apps && S.apps.apps) || [];
    for (var i = 0; i < list.length; i++) {
      if (list[i].pkg === pkg && list[i].userId === uid) return list[i];
    }
    return null;
  }

  function describeDirection(g, userLabel) {
    var dir = DIRECTION_NAMES[g.direction] || '未知';
    var fps = g.fps > 0 ? (g.fps + 'Hz') : '跟随全局';
    var who = userLabel || (g.userId >= 0 ? ('用户 ' + g.userId) : '全部用户');
    return who + ' · ' + dir + ' · ' + fps + ' · ' + g.pkg;
  }

  function appIconHtml(entry) {
    if (entry && entry.icon) {
      return '<div class="app-icon"><img loading="lazy" src="ksu://icon/' + esc(entry.pkg) + '" alt="" onerror="this.remove()"></div>';
    }
    return '<div class="app-icon"></div>';
  }

  function appsPageHtml() {
    var filters = [['User', '用户应用'], ['System', '系统应用'], ['All', '全部']];
    var chips = '';
    for (var i = 0; i < filters.length; i++) {
      chips += '<button class="chip ' + (appsUi.filter === filters[i][0] ? 'active' : '') + '" data-action="set-filter" data-filter="' + filters[i][0] + '">' + filters[i][1] + '</button>';
    }
    var h = topbar('应用列表', {
      action: S.appsLoading ? '加载中' : '刷新',
      actionAction: 'reload-apps',
      actionId: 'appsReloadBtn'
    });
    h += '<div class="scroll">';
    h += '<div class="card"><div class="chip-row filters">' + chips + '</div></div>';
    h += '<div class="card"><div class="search-row">' +
      '<input id="appsSearch" class="search-input" type="text" enterkeyhint="search" autocomplete="off" spellcheck="false" placeholder="搜索应用名或包名" value="' + esc(appsUi.query) + '">' +
      '<button class="text-btn" id="appsClear" data-action="clear-query"' + (appsUi.query ? '' : ' hidden') + '>清除</button>' +
      '</div></div>';
    h += '<div id="appsBody"></div>';
    h += '</div>';
    return h;
  }

  function appsBodyHtml() {
    var games = (S.state && S.state.games) || [];
    var entries = {};
    var appList = (S.apps && S.apps.apps) || [];
    for (var i = 0; i < appList.length; i++) entries[appList[i].pkg + '@' + appList[i].userId] = appList[i];

    var q = appsUi.query.trim().toLowerCase();
    function matches(pkg, label) {
      if (!q) return true;
      return pkg.toLowerCase().indexOf(q) >= 0 || String(label || '').toLowerCase().indexOf(q) >= 0;
    }

    var h = '';
    if (S.apps && S.apps.problem) {
      h += '<div class="group-title">提示</div>';
      h += '<div class="card"><div class="empty-card" style="color:var(--error)">' + esc(S.apps.problem) + '</div></div>';
    }

    var shownGames = games.filter(function (g) {
      var e = entries[g.pkg + '@' + g.userId];
      return matches(g.pkg, e ? e.label : null);
    });

    h += '<div class="group-title">已配置（' + shownGames.length + (q ? ' / ' + games.length : '') + '）</div>';
    if (shownGames.length === 0) {
      h += '<div class="card"><div class="empty-card">' + esc(q ? ('没有匹配「' + appsUi.query + '」的已配置应用。') : '还没有添加应用。在下方列表里点一下即可加入。') + '</div></div>';
    } else {
      for (var g = 0; g < shownGames.length; g++) {
        var cfg = shownGames[g];
        var e = entries[cfg.pkg + '@' + cfg.userId] || null;
        var base = e;
        if (!base && cfg.userId < 0) {
          for (var bi = 0; bi < appList.length; bi++) { if (appList[bi].pkg === cfg.pkg) { base = appList[bi]; break; } }
        }
        var label = base ? base.label : cfg.pkg;
        var userLabel = e ? e.userLabel : null;
        h += '<div class="card"><div class="row app-row clickable" data-action="edit-game" data-pkg="' + esc(cfg.pkg) + '" data-uid="' + cfg.userId + '">' +
          appIconHtml(base) +
          '<div class="app-meta"><div class="label">' + esc(label) + '</div><div class="sub">' + esc(describeDirection(cfg, userLabel)) + '</div></div>' +
          '<button class="text-btn" data-action="remove-game" data-pkg="' + esc(cfg.pkg) + '" data-uid="' + cfg.userId + '">移除</button>' +
          '</div></div>';
      }
    }

    var candidates = appList.filter(function (app) {
      var pass = appsUi.filter === 'User' ? !app.system : (appsUi.filter === 'System' ? !!app.system : true);
      return pass && matches(app.pkg, app.label);
    });

    h += '<div class="group-title">可添加（' + candidates.length + '）</div>';
    if (S.appsLoading) {
      h += '<div class="card"><div class="loading-row">正在读取应用列表…</div></div>';
    }
    for (var c = 0; c < candidates.length; c++) {
      var app = candidates[c];
      var conf = configFor(games, app.pkg, app.userId);
      var added = !!conf;
      var sub = conf ? describeDirection(conf, app.userLabel) : (app.userLabel + ' · ' + app.pkg);
      h += '<div class="card"><div class="row app-row clickable" data-action="pick-app" data-pkg="' + esc(app.pkg) + '" data-uid="' + app.userId + '">' +
        appIconHtml(app) +
        '<div class="app-meta"><div class="label">' + esc(app.label) + '</div><div class="sub">' + esc(sub) + '</div></div>' +
        '<span class="app-trailing' + (added ? ' added' : '') + '">' + (added ? '已添加' : '添加') + '</span>' +
        '</div></div>';
    }
    return h;
  }

  function renderAppsBody() {
    var body = document.getElementById('appsBody');
    if (!body) return;
    body.innerHTML = appsBodyHtml();
  }

  function renderSheet() {
    var wrap = document.getElementById('sheetWrap');
    var card = document.getElementById('sheetCard');
    if (!wrap || !card) return;
    if (!appsUi.editing) { wrap.hidden = true; card.innerHTML = ''; return; }
    var pkg = appsUi.editing.pkg;
    var uid = appsUi.editing.uid;
    var target = configFor((S.state && S.state.games) || [], pkg, uid);
    if (!target) { appsUi.editing = null; wrap.hidden = true; card.innerHTML = ''; return; }
    var entry = appEntryOf(pkg, uid);
    var userLabel = entry ? entry.userLabel : null;
    var h = '<div class="sheet-title">屏幕方向</div>';
    h += '<div class="sheet-sub">' + esc(userLabel ? (pkg + ' · ' + userLabel) : pkg) + '</div>';
    for (var d = 0; d < 4; d++) {
      var hint = DIRECTION_HINTS[d] + (d === 2 ? '（本机按竖屏处理）' : '');
      h += '<div class="option-row" data-action="set-direction" data-pkg="' + esc(pkg) + '" data-uid="' + uid + '" data-dir="' + d + '">' +
        '<div class="option-main"><div class="t-title">' + DIRECTION_NAMES[d] + '</div><div class="t-summary">' + esc(hint) + '</div></div>' +
        (target.direction === d ? '<span class="option-selected">已选</span>' : '') +
        '</div>';
    }
    h += '<div class="sheet-actions"><button class="text-btn" data-action="close-sheet">取消</button></div>';
    card.innerHTML = h;
    wrap.hidden = false;
  }

  function logHtml() {
    var busy = S.logBusy;
    var h = topbar('运行日志', {
      action: busy ? '读取中' : '刷新',
      actionAction: 'reload-log',
      actionId: 'logReloadBtn'
    });
    h += '<div class="scroll">';
    h += '<div class="card log-card">' +
      '<div class="t-title">导出诊断包</div>' +
      '<div class="t-summary" style="margin-top:4px">一次收集设备信息、方向与帧率状态、配置和最近日志，并自动附上能看出来的问题。报障只发这一个文件就够。</div>' +
      '<div class="log-actions"><button class="text-btn" data-action="export-log"' + (S.exporting ? ' disabled' : '') + '>' + (S.exporting ? '正在导出…' : '导出到 Download/HyperAxn') + '</button></div>' +
      '</div>';
    if (!S.logLines || S.logLines.length === 0) {
      h += '<div class="card"><div class="empty-card" style="padding:20px;font-size:14px">' + (busy ? '读取中…' : '暂无日志。开启「详细日志」后会产生记录。') + '</div></div>';
    } else {
      h += '<div class="card log-lines-card"><div>';
      for (var i = S.logLines.length - 1; i >= 0; i--) {
        h += '<div class="log-line">' + esc(S.logLines[i]) + '</div>';
      }
      h += '</div></div>';
    }
    h += '<div class="spacer-8"></div>';
    h += '<div class="log-foot">日志位置：' + esc(DATA_DIR + '/rotate.log') + '（需 root 读取）</div>';
    h += '</div>';
    return h;
  }

  function sliderText(key, value) {
    if (key === 'glassAlpha') return Math.trunc(Number(value) * 100) + '%';
    return Math.trunc(Number(value)) + ' dp';
  }

  function sliderRow(label, key, min, max, step, value, text) {
    var pct = ((Number(value) - min) / (max - min)) * 100;
    if (pct < 0) pct = 0;
    if (pct > 100) pct = 100;
    return '<div class="slider-row">' +
      '<div class="slider-head"><span class="t-title">' + esc(label) + '</span><span class="t-summary" data-slider-label="' + key + '">' + esc(text) + '</span></div>' +
      '<input class="slider" type="range" data-slider="' + key + '" min="' + min + '" max="' + max + '" step="' + step + '" value="' + value + '" style="--fill:' + pct.toFixed(2) + '%">' +
      '</div>';
  }

  function settingsHtml() {
    var a = appearance;
    var themes = [['FollowSystem', '跟随系统'], ['Light', '浅色'], ['Dark', '深色']];
    var bgs = [['None', '纯色'], ['Gradient', '渐变'], ['Image', '图片']];
    var themeChips = '';
    var bgChips = '';
    for (var i = 0; i < themes.length; i++) {
      themeChips += '<button class="chip ' + (a.themeMode === themes[i][0] ? 'active' : '') + '" data-action="set-theme" data-value="' + themes[i][0] + '">' + themes[i][1] + '</button>';
    }
    for (var j = 0; j < bgs.length; j++) {
      bgChips += '<button class="chip ' + (a.bgMode === bgs[j][0] ? 'active' : '') + '" data-action="set-bgmode" data-value="' + bgs[j][0] + '">' + bgs[j][1] + '</button>';
    }

    var h = topbar('外观设置');
    h += '<div class="scroll">';

    h += '<div class="group-title">主题</div>';
    h += '<div class="card"><div class="chip-row">' + themeChips + '</div></div>';

    h += '<div class="group-title">背景</div>';
    h += '<div class="card"><div class="chip-row">' + bgChips + '</div>';
    if (a.bgMode === 'Image') {
      h += '<div class="action-row"><button class="text-btn" data-action="pick-bg-image">重新选择图片</button></div>';
    }
    h += '</div>';

    h += '<div class="group-title">模糊与透明度</div>';
    h += '<div class="card">';
    h += toggleRow('背景模糊', a.blurEnabled ? ('模糊半径 ' + Math.trunc(a.blurRadius) + ' dp') : '已关闭', !!a.blurEnabled, 'toggle-blur');
    if (a.blurEnabled) {
      h += sliderRow('模糊半径', 'blurRadius', 0, 40, 1, Math.round(a.blurRadius), Math.trunc(a.blurRadius) + ' dp');
    }
    h += sliderRow('界面不透明度', 'glassAlpha', 0.3, 1, 0.01, a.glassAlpha, sliderText('glassAlpha', a.glassAlpha));
    h += '</div>';

    h += '<div class="group-title">底部导航栏</div>';
    h += '<div class="card">' + toggleRow('低栏毛玻璃', a.barBlur ? '实时采样背后内容做玻璃模糊' : '关闭后改用主题实色填充', !!a.barBlur, 'toggle-bar-blur') + '</div>';

    h += '<div class="group-title">更新</div>';
    h += '<div class="card"><div class="row clickable" data-action="check-new-version">' +
      '<div class="row-main"><div class="t-title">检测新版本</div>' +
      '<div class="t-summary">发现新版本将强制下载安装最新版并热重载</div></div>' +
      '<span class="link-row-arrow">›</span></div></div>';

    h += '<div class="group-title">其他</div>';
    h += '<div class="card"><div class="row clickable" data-action="open-about">' +
      '<div class="row-main"><div class="t-title">关于</div><div class="t-summary">作者、反馈渠道与技术信息</div></div>' +
      '<span class="link-row-arrow">›</span></div></div>';

    h += '<div class="group-title">卸载</div>';
    h += '<div class="card"><div class="row clickable" data-action="open-uninstall">' +
      '<div class="row-main"><div class="t-title" style="color:var(--error)">卸载模块</div>' +
      '<div class="t-summary">停止守护进程、恢复系统旋转设置，并删除全部配置</div></div></div></div>';

    h += '</div>';
    return h;
  }

  function aboutHtml() {
    var ver = (S.moduleProps && S.moduleProps.version) || (S.state && S.state.version) || null;
    var h = topbar('关于', { nav: '返回', navAction: 'about-back' });
    h += '<div class="scroll">';
    h += '<div class="about-head"><div class="about-avatar">' + ABOUT_AVATAR_SVG + '</div>' +
      '<div class="about-name">Hyper Axn</div>' +
      '<div class="about-ver">' + esc(ver ? ('模块 ' + ver) : '模块未安装') + '</div></div>';

    h += '<div class="group-title">作者</div>';
    h += '<div class="card"><div class="row"><div class="row-main"><div class="t-title">' + esc(ABOUT_AUTHOR) + '</div>' +
      '<div class="t-summary">游戏方向与满帧锁定模块开发者</div></div></div></div>';

    h += '<div class="group-title">反馈与交流</div>';
    h += '<div class="card">';
    h += '<div class="row clickable" data-action="open-link" data-url="' + esc(ABOUT_QQ_GROUP) + '"><div class="row-main"><div class="t-title">QQ 群</div></div><span class="link-row-arrow">›</span></div>';
    h += '<div class="row clickable" data-action="open-link" data-url="' + esc(ABOUT_COOLAPK) + '"><div class="row-main"><div class="t-title">酷安主页</div></div><span class="link-row-arrow">›</span></div>';
    h += '<div class="row clickable" data-action="open-link" data-url="' + esc(ABOUT_TELEGRAM) + '"><div class="row-main"><div class="t-title">Telegram 群组</div></div><span class="link-row-arrow">›</span></div>';
    h += '<div class="row clickable" data-action="open-link" data-url="' + esc(ABOUT_GITHUB) + '"><div class="row-main"><div class="t-title">GitHub 项目</div></div><span class="link-row-arrow">›</span></div>';
    h += '</div>';

    h += '<div class="group-title">技术信息</div>';
    h += '<div class="card">';
    h += '<div class="row"><div class="row-main"><div class="t-title">模块 ID</div></div><span class="t-summary" style="margin-top:0">axn_lock</span></div>';
    h += '<div class="row"><div class="row-main"><div class="t-title">数据目录</div></div><span class="t-summary" style="margin-top:0">/data/adb/rotate_lock_right</span></div>';
    h += '<div class="row"><div class="row-main"><div class="t-title">守护进程</div></div><span class="t-summary" style="margin-top:0">lockd（Rust 实现）</span></div>';
    h += '</div>';

    h += '</div>';
    return h;
  }

  function replaceHtml(id, html) {
    var el = document.getElementById(id);
    if (!el) return;
    var oldScroll = el.querySelector('.scroll');
    var top = oldScroll ? oldScroll.scrollTop : 0;
    el.innerHTML = html;
    var newScroll = el.querySelector('.scroll');
    if (newScroll) newScroll.scrollTop = top;
  }

  function updateNav() {
    var items = document.querySelectorAll('#nav .nav-item');
    for (var i = 0; i < items.length; i++) {
      var on = items[i].getAttribute('data-tab') === tab;
      items[i].classList.toggle('active', on);
      items[i].setAttribute('aria-selected', on ? 'true' : 'false');
    }
  }

  function renderActive() {
    var pages = document.querySelectorAll('.page');
    for (var i = 0; i < pages.length; i++) pages[i].hidden = true;
    var isAbout = tab === 'settings' && showAbout;
    if (isAbout) {
      replaceHtml('page-about', aboutHtml());
      document.getElementById('page-about').hidden = false;
    } else if (tab === 'home') {
      replaceHtml('page-home', homeHtml());
      document.getElementById('page-home').hidden = false;
    } else if (tab === 'apps') {
      replaceHtml('page-apps', appsPageHtml());
      document.getElementById('page-apps').hidden = false;
      renderAppsBody();
    } else if (tab === 'log') {
      replaceHtml('page-log', logHtml());
      document.getElementById('page-log').hidden = false;
    } else if (tab === 'settings') {
      replaceHtml('page-settings', settingsHtml());
      document.getElementById('page-settings').hidden = false;
    }
    updateNav();
    renderSheet();
  }

  async function refreshState() {
    if (S.root === 'granted') {
      try { S.state = await loadModuleState(); } catch (e) {}
    }
    if (tab === 'apps') {
      renderAppsBody();
      renderSheet();
    } else if (tab === 'home' || (tab === 'settings' && showAbout)) {
      renderActive();
    }
  }

  function ensureRoot() {
    if (S.root === 'granted') return true;
    showMessage('未获得 root 权限，请在授权窗口中允许');
    return false;
  }

  async function toggleFlag(path, on) {
    if (!ensureRoot()) return;
    try {
      await exec(on ? ("mkdir -p '" + DATA_DIR + "'; touch '" + path + "'") : ("rm -f '" + path + "'"));
    } catch (e) {}
    var chk = { stdout: '', errno: 1 };
    try { chk = await exec("test -f '" + path + "' && echo yes"); } catch (e) {}
    var ok = (chk.stdout.trim() === 'yes') === on;
    if (!ok) showMessage('写入失败：' + path.substring(path.lastIndexOf('/') + 1));
    await refreshState();
  }

  async function restartLockdQuiet() {
    try {
      // v1.8.0：lockd 是 supervisor(lockd-sup) + worker(lockd) 双进程。
      // 必须先杀 supervisor 再杀 worker，否则 supervisor 会把 worker 再拉起来。
      await exec("pkill -x lockd-sup 2>/dev/null; pkill -x lockd 2>/dev/null; sleep 0.5; setsid '" + P.LOCKD + "' </dev/null >/dev/null 2>&1 & sleep 0.4; pgrep -x lockd >/dev/null 2>&1 || pgrep -x lockd-sup >/dev/null 2>&1");
    } catch (e) {}
  }

  async function doRestartLockd() {
    if (!ensureRoot()) return;
    await restartLockdQuiet();
    await refreshState();
    showMessage(S.state.lockdRunning ? '守护进程已重启' : '重启失败，请查看日志');
  }

  async function setForceFps(fps) {
    if (!ensureRoot()) return;
    var ok = false;
    try {
      if (fps <= 0) {
        await exec("rm -f '" + P.FORCE_FPS + "'");
        var r = await exec("test ! -e '" + P.FORCE_FPS + "' && echo gone");
        ok = r.stdout.trim() === 'gone';
      } else {
        await exec("mkdir -p '" + DATA_DIR + "'; echo " + fps + " > '" + P.FORCE_FPS + "'");
        var r2 = await exec("cat '" + P.FORCE_FPS + "' 2>/dev/null");
        ok = toIntOrNull(r2.stdout.trim()) === fps;
      }
    } catch (e) {}
    if (!ok) showMessage('强锁帧率写入失败');
    await refreshState();
  }

  async function setFpsDiehot(diehot) {
    if (!ensureRoot()) return;
    var ok = false;
    try {
      if (diehot) {
        await exec("mkdir -p '" + DATA_DIR + "'; echo diehot > '" + P.FPS_MODE + "'");
        var r = await exec("cat '" + P.FPS_MODE + "' 2>/dev/null");
        ok = r.stdout.trim() === 'diehot';
      } else {
        await exec("rm -f '" + P.FPS_MODE + "'");
        var r2 = await exec("test ! -e '" + P.FPS_MODE + "' && echo gone");
        ok = r2.stdout.trim() === 'gone';
      }
    } catch (e) {}
    if (!ok) showMessage('强锁模式写入失败');
    await refreshState();
  }

  async function toggleCloudGuard(on) {
    if (!ensureRoot()) return;
    var ok = false;
    try {
      if (on) {
        await exec("rm -f '" + P.CLOUD_GUARD_OFF + "'");
      } else {
        await exec("mkdir -p '" + DATA_DIR + "'; touch '" + P.CLOUD_GUARD_OFF + "'");
      }
      var chk = await exec("test -f '" + P.CLOUD_GUARD_OFF + "' && echo yes");
      var exists = chk.stdout.trim() === 'yes';
      ok = exists === !on;
    } catch (e) {}
    if (!ok) showMessage('小米云控压制设置写入失败');
    await refreshState();
  }

  function installedUsersOf(pkg) {
    var list = (S.apps && S.apps.apps) || [];
    var out = [];
    for (var i = 0; i < list.length; i++) {
      if (list[i].pkg === pkg && out.indexOf(list[i].userId) < 0) out.push(list[i].userId);
    }
    return out;
  }

  function mutateGames(tag, fn) {
    gamesQueue = gamesQueue.then(async function () {
      var ok = false;
      try {
        var current = await loadGames();
        var next = fn(current);
        if (!next) {
          ok = true;
        } else {
          ok = await saveGames(next);
          if (ok) await restartLockdQuiet();
        }
      } catch (e) {
        ok = false;
      }
      await refreshState();
      showMessage(ok ? '已保存，守护进程已重启生效' : ('保存失败：' + tag));
    }).catch(function () {});
    return gamesQueue;
  }

  function pickApp(pkg, uid) {
    mutateGames('添加 ' + pkg, function (current) {
      if (configFor(current, pkg, uid)) return null;
      return current.concat([{ pkg: pkg, direction: 3, fps: 0, userId: uid }]);
    });
  }

  function removeGame(pkg, uid) {
    var others = installedUsersOf(pkg).filter(function (u) { return u !== uid; });
    mutateGames('移除 ' + pkg, function (current) {
      var own = current.filter(function (g) { return g.pkg === pkg && g.userId === uid; });
      if (own.length > 0) {
        return current.filter(function (g) { return !(g.pkg === pkg && g.userId === uid); });
      }
      var wildcard = null;
      for (var i = 0; i < current.length; i++) {
        if (current[i].pkg === pkg && current[i].userId < 0) { wildcard = current[i]; break; }
      }
      if (!wildcard) return null;
      var rest = current.filter(function (g) { return g !== wildcard; });
      return rest.concat(others.map(function (u) {
        return { pkg: wildcard.pkg, direction: wildcard.direction, fps: wildcard.fps, userId: u };
      }));
    });
  }

  function setGameDirection(pkg, uid, direction) {
    mutateGames('改方向 ' + pkg, function (current) {
      var hasOwn = false;
      for (var i = 0; i < current.length; i++) {
        if (current[i].pkg === pkg && current[i].userId === uid) { hasOwn = true; break; }
      }
      if (hasOwn) {
        return current.map(function (g) {
          if (g.pkg === pkg && g.userId === uid) {
            return { pkg: g.pkg, direction: direction, fps: g.fps, userId: g.userId };
          }
          return g;
        });
      }
      var c = configFor(current, pkg, uid);
      if (c) return current.concat([{ pkg: c.pkg, direction: direction, fps: c.fps, userId: uid }]);
      return null;
    });
  }

  async function loadApps(force) {
    if (S.appsLoading) return;
    if (!force && S.apps) return;
    S.appsLoading = true;
    var btn = document.getElementById('appsReloadBtn');
    if (btn) btn.textContent = '加载中';
    renderAppsBody();
    try {
      S.apps = await fetchInstalledApps();
    } catch (e) {
      S.apps = { apps: [], problem: '读取应用列表失败：' + (e && e.message ? e.message : e) };
    }
    S.appsLoading = false;
    var btn2 = document.getElementById('appsReloadBtn');
    if (btn2) btn2.textContent = '刷新';
    if (tab === 'apps') {
      renderAppsBody();
      renderSheet();
    }
  }

  async function reloadLog() {
    if (S.logReloading) return;
    S.logReloading = true;
    S.logBusy = true;
    if (tab === 'log') {
      var btn = document.getElementById('logReloadBtn');
      if (btn) btn.textContent = '读取中';
    }
    var lines = [];
    try {
      var r = await exec('tail -n 400 ' + P.ROTATE_LOG + ' 2>/dev/null');
      var raw = (r.stdout || '').split('\n');
      for (var i = 0; i < raw.length; i++) if (raw[i].trim() !== '') lines.push(raw[i]);
    } catch (e) {}
    S.logLines = lines;
    S.logBusy = false;
    S.logReloading = false;
    if (tab === 'log') renderActive();
  }

  function splitSections(raw) {
    return parseSectionMap(raw);
  }

  function diagnose(dev, sec) {
    var out = [];
    var rot = sec.ROTATION || '';
    var pid = (sec.PID || '').trim();
    var settings = (sec.SETTINGS || '').split('\n').filter(function (l) { return l.trim() !== ''; });
    if (!pid) out.push('⚠ lockd 未运行：模块没起来，先在 KernelSU 里确认模块已启用并重启过。');
    if (!dev.rooted) out.push('⚠ 当前 shell 拿不到 root：方向/帧率相关操作都需要 root 授权。');
    if (rot.indexOf('mIgnoreOrientationRequest=null') >= 0) {
      out.push('说明：本机 set-ignore-orientation-request 不可用（HyperOS 常见），lockd 会自动跳过它，改走 compat 反横屏 + fixed-to-user-rotation，属正常。');
    }
    if (rot.indexOf('mIgnoreOrientationRequest=true') >= 0) {
      out.push('⚠ mIgnoreOrientationRequest=true：系统正把不匹配方向的界面塞进 letterbox（黑边/缩小），v1.8.0 起已改用 false 复位，出现这行说明仍在跑旧版 lockd。');
    }
    if (settings.length > 0 && settings[0].trim() === '1' && pid) {
      out.push('说明：accelerometer_rotation=1（自动旋转开），若正在游戏中可能被系统跟着重力转。');
    }
    var sf = sec.SFMODE || '';
    var sfId = parseSfActiveId(sf);
    if (sfId !== null) {
      var sfModes = parseSfModes(sec.SFRAW || '');
      var rateTxt = '';
      for (var di = 0; di < sfModes.length; di++) {
        if (sfModes[di].id === sfId) { rateTxt = '（' + fmtRate(sfModes[di].rate) + '）'; break; }
      }
      out.push('当前 display mode id=' + sfId + rateTxt + '，支持档位见上（Android 13 的 dump 用 refreshRate=/activeModeId=，已兼容）。');
    }
    if (dev.romFamily === 'Xiaomi/HyperOS') {
      out.push('提示：HyperOS 上应用硬声明 LANDSCAPE 时，普通 user-rotation 锁不住，lockd 靠 compat OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE 翻转，该 compat 对已在运行的进程不生效，需重启游戏（lockd 启动时会预置）。');
    }
    if (out.length === 0) out.push('未发现明显配置问题。');
    return out;
  }

  async function buildDiagnostic() {
    var dev = S.device || (await loadDeviceInfo());
    var ts = '';
    try { ts = ((await exec('date +%Y%m%d-%H%M%S')).stdout || '').trim(); } catch (e) {}
    var script =
      "echo ==VER==; grep -m1 '^version=' " + P.MODULE_PROP + ' 2>/dev/null | cut -d= -f2; ' +
      "echo ==VC==; grep -m1 '^versionCode=' " + P.MODULE_PROP + ' 2>/dev/null | cut -d= -f2; ' +
      'echo ==PID==; pgrep -x lockd; ' +
      'echo ==SUP==; pgrep -x lockd-sup; ' +
      "echo ==UPTIME==; ps -o etime= -p $(pgrep -x lockd 2>/dev/null) 2>/dev/null | tr -d ' '; " +
      'echo ==FLAGS==; for f in ' + [P.LOCK_ENABLED, P.KEEP_ORIENT_LOCK, P.DEBUG_FLAG, P.AUTO_RESOLUTION, P.MANUAL_LOCK].join(' ') + '; do ' +
      "printf '%s=' \"$(basename $f)\"; test -e $f && (cat $f 2>/dev/null || echo yes) || echo no; done; " +
      "echo ==ROTATION==; dumpsys window displays 2>/dev/null " +
      "| grep -oE 'mRotation=[0-9]+|mProposedRotation=-?[0-9]+|mCurrentAppOrientation=[A-Z_]*|" +
      "mFixedToUserRotation=(true|false)|mUserRotation=[A-Z_0-9]+|" +
      "mUserRotationMode=[A-Z_]+|mIgnoreOrientationRequest=[a-z]+' | sort -u; " +
      'echo ==WMSET==; wm get-ignore-orientation-request; ' +
      'echo ==SETTINGS==; settings get system accelerometer_rotation; ' +
      'settings get system user_rotation; ' +
      // SurfaceFlinger 只 dump 一次（原来 3 次），兼容 Android 13 的 refreshRate=/activeModeId=
      'SF=$(dumpsys SurfaceFlinger 2>/dev/null); ' +
      "echo ==SFMODE==; printf '%s\\n' \"$SF\" | grep -m1 -oE 'activeMode=\\{id=[0-9]+|activeModeId=[0-9]+'; " +
      "echo ==VSYNC==; printf '%s\\n' \"$SF\" | grep -oE '(vsyncRate|refreshRate)=[0-9.]+' | cut -d= -f2 | sort -rnu; " +
      "echo ==SFRAW==; printf '%s\\n' \"$SF\" | grep -A30 'displayModes=' | head -32; " +
      "echo ==BACKDOOR==; printf '%s\\n' \"$SF\" | grep -A4 'Backdoor=' | head -6; " +
      "echo ==FG==; dumpsys activity activities 2>/dev/null | grep -oE '\\* Task\\{[^}]*visible=true[^}]*' | head -3; " +
      'echo ==GAMES==; cat ' + P.GAMES_CONF + ' 2>/dev/null; ' +
      "echo ==ERRLOG==; tail -n " + LOG_MAX_LINES + ' ' + P.ROTATE_LOG + " 2>/dev/null | grep -aE '失败|错误|rc=[1-9]|顶掉|未转|compat|error|fail' | tail -60; " +
      'echo ==LOG==; tail -n ' + LOG_MAX_LINES + ' ' + P.ROTATE_LOG + ' 2>/dev/null';

    var raw = '';
    try { raw = (await exec(script)).stdout || ''; } catch (e) {}
    var sec = splitSections(raw);
    var lines = [];
    function P_(s) { lines.push(s); }

    P_('===== Hyper Axn 诊断包 =====');
    P_('导出时间：' + ts);
    P_('模块版本：' + ((sec.VER || '').trim() || '?'));
    P_('版本号：' + ((sec.VC || '').trim() || '?'));
    P_('');
    P_('===== 设备信息 =====');
    P_(deviceAsReport(dev));
    P_('');
    P_('===== 运行状态 =====');
    var pid = (sec.PID || '').trim();
    var supPid = (sec.SUP || '').trim();
    P_('lockd：' + (pid ? ('运行中 (pid=' + pid + ', 已跑 ' + ((sec.UPTIME || '').trim()) + ')') : '未运行'));
    P_('看门狗(lockd-sup)：' + (supPid ? ('运行中 (pid=' + supPid + ')') : '未运行（旧版或异常）'));
    P_('开关文件：');
    (sec.FLAGS || '').split('\n').forEach(function (l) { if (l.trim() !== '') P_('  ' + l); });
    P_('');
    P_('===== 方向诊断 =====');
    (sec.ROTATION || '').split('\n').forEach(function (l) { if (l.trim() !== '') P_('  ' + l); });
    P_('  wm get-ignore-orientation-request: ' + ((sec.WMSET || '').trim()));
    var settings = (sec.SETTINGS || '').split('\n').filter(function (l) { return l.trim() !== ''; });
    P_('  accelerometer_rotation=' + ((settings[0] || '?').trim()) + '  user_rotation=' + ((settings[1] || '?').trim()));
    P_('');
    P_('===== 帧率诊断 =====');
    P_('  activeMode: ' + ((sec.SFMODE || '').trim()));
    P_('  支持档位: ' + (sec.VSYNC || '').split('\n').filter(function (l) { return l.trim() !== ''; }).join(' / '));
    var sfRaw = (sec.SFRAW || '').split('\n').filter(function (l) { return l.trim() !== ''; });
    if (sfRaw.length > 0) {
      P_('  SF 档位原始输出:');
      sfRaw.forEach(function (l) { P_('    ' + l.trim()); });
    }
    P_('  per-UID 覆盖(Backdoor):');
    (sec.BACKDOOR || '').split('\n').forEach(function (l) { if (l.trim() !== '') P_('    ' + l); });
    P_('');
    P_('===== 前台任务 =====');
    (sec.FG || '').split('\n').forEach(function (l) { if (l.trim() !== '') P_('  ' + l); });
    P_('');
    P_('===== 游戏配置 =====');
    (sec.GAMES || '').split('\n').forEach(function (l) { if (l.trim() !== '') P_('  ' + l); });
    P_('');
    P_('===== 自动诊断 =====');
    diagnose(dev, sec).forEach(function (l) { P_('  ' + l); });
    P_('');
    P_('===== 异常摘要 =====');
    var err = (sec.ERRLOG || '').split('\n').filter(function (l) { return l.trim() !== ''; });
    if (err.length === 0) P_('  （无）');
    else err.forEach(function (l) { P_('  ' + l); });
    P_('');
    P_('===== rotate.log（最近 ' + LOG_MAX_LINES + ' 行）=====');
    (sec.LOG || '').split('\n').forEach(function (l) { P_(l); });

    var content = lines.join('\n') + '\n';
    var name = 'HyperAxn_诊断_' + ((dev.device || 'device')) + '_' + ts + '.txt';
    return { content: content, name: name };
  }

  async function doExportLog() {
    if (S.exporting) return;
    if (!ensureRoot()) return;
    S.exporting = true;
    if (tab === 'log') renderActive();
    try {
      var diag = await buildDiagnostic();
      await exec("mkdir -p '/storage/emulated/0/Download/HyperAxn'");
      var path = '/storage/emulated/0/Download/HyperAxn/' + diag.name;
      var ok = await writeTextAtomic(path, diag.content);
      if (ok) await exec("chmod 644 '" + path + "'");
      var chk = await exec("test -s '" + path + "' && echo yes");
      S.exporting = false;
      if (chk.stdout.trim() === 'yes') showMessage('诊断包已导出到 ' + path);
      else showMessage('导出失败，请确认 root 权限');
    } catch (e) {
      S.exporting = false;
      showMessage('导出失败，请确认 root 权限');
    }
    if (tab === 'log') renderActive();
  }

  function renderUninstallDialog() {
    var card = document.getElementById('uninstallCard');
    var wrap = document.getElementById('uninstallWrap');
    if (!card || !wrap) return;
    var busy = S.uninstalling;
    var h = '<div class="dialog-title">卸载模块？</div>' +
      '<div class="dialog-text">将立即停止守护进程（含看门狗）、恢复系统旋转设置，并彻底删除模块目录、全部配置与更新缓存。此操作不可撤销，删除后无需重启即生效。</div>';
    if (!busy) h += '<div class="dialog-count" id="uninstallCountdown">' + uninstallRemain + ' 秒后自动取消</div>';
    h += '<div class="dialog-actions">' +
      '<button class="text-btn" data-action="uninstall-dismiss"' + (busy ? ' disabled' : '') + '>取消</button>' +
      '<button class="text-btn error" data-action="uninstall-confirm"' + (busy ? ' disabled' : '') + '>' + (busy ? '卸载中…' : '确认卸载') + '</button>' +
      '</div>';
    card.innerHTML = h;
    wrap.hidden = false;
  }

  function openUninstallDialog() {
    if (S.uninstalling) return;
    uninstallRemain = 15;
    renderUninstallDialog();
    if (uninstallTimer) clearInterval(uninstallTimer);
    uninstallTimer = setInterval(function () {
      if (S.uninstalling) return;
      uninstallRemain--;
      if (uninstallRemain <= 0) { closeUninstallDialog(); return; }
      var el = document.getElementById('uninstallCountdown');
      if (el) el.textContent = uninstallRemain + ' 秒后自动取消';
    }, 1000);
  }

  function closeUninstallDialog() {
    if (S.uninstalling) return;
    var wrap = document.getElementById('uninstallWrap');
    if (wrap) wrap.hidden = true;
    if (uninstallTimer) { clearInterval(uninstallTimer); uninstallTimer = null; }
  }

  async function doUninstall() {
    if (S.uninstalling) return;
    if (!ensureRoot()) return;
    S.uninstalling = true;
    renderUninstallDialog();
    showMessage('正在卸载模块…');
    // v1.7.0 的 bug：数组里 `MOD=xxx` 与后面命令用空格拼成一行，
    // sh 里前缀赋值只对紧跟的那一条命令生效，后面的 $MOD / $DATA 全是空，
    // 于是 `rm -rf $MOD` 变成 `rm -rf`，什么都没删，永远报「卸载失败」。
    // 这里改为每个赋值单独 `;` 结尾，并在 `cd /` 之后执行，确保 cwd 不在被删目录里。
    var script = [
      'MOD=' + MODULE_DIR + ';',
      'DATA=' + DATA_DIR + ';',
      'cd /;',
      // 1) 停守护：先 supervisor 再 worker（反了 supervisor 会把 worker 重新拉起来）
      'pkill -x lockd-sup 2>/dev/null;',
      'if [ -f "$MOD/watchdog.pid" ]; then kill -9 "$(cat "$MOD/watchdog.pid" 2>/dev/null)" 2>/dev/null; rm -f "$MOD/watchdog.pid"; fi;',
      'for p in $(pidof lockd); do kill -9 "$p" 2>/dev/null; done;',
      'pkill -x lockd-sup 2>/dev/null;',
      'pkill -x lockd 2>/dev/null;',
      'sleep 0.4;',
      // 2) 模块自带 uninstall.sh：恢复方向/自动旋转、关掉 compat 覆盖、删数据目录
      'if [ -f "$MOD/uninstall.sh" ]; then sh "$MOD/uninstall.sh" >/dev/null 2>&1; fi;',
      // 3) 兜底复位系统设置
      'wm fixed-to-user-rotation default 2>/dev/null;',
      'wm set-ignore-orientation-request false 2>/dev/null;',
      'settings put system accelerometer_rotation 1 2>/dev/null;',
      'settings put system user_rotation 0 2>/dev/null;',
      // 4) 彻底删除：模块目录、待生效更新目录、数据目录、更新包缓存、旧看门狗日志
      'for i in 1 2 3; do rm -rf "$MOD" "$DATA" /data/adb/modules_update/axn_lock /data/local/tmp/hyperaxn_update.zip /data/local/tmp/axn_hot_reload.sh "$MOD/watchdog.log" 2>/dev/null; [ ! -d "$MOD" ] && [ ! -d "$DATA" ] && break; sleep 0.3; done;',
      // 5) 还删不掉（极少见）→ 用 KernelSU 卸载标记兜底，重启后管理器也会清掉
      'if [ -d "$MOD" ] || [ -d "$DATA" ]; then for k in /data/adb/ksu/bin/ksud /data/adb/ksud/bin/ksud; do [ -x "$k" ] && "$k" module uninstall axn_lock >/dev/null 2>&1 && break; done; touch "$MOD/remove" 2>/dev/null; fi;',
      'if [ ! -d "$MOD" ] && [ ! -d "$DATA" ]; then echo __GONE__; else echo __LEFT__; fi'
    ].join('\n');
    var ok = false;
    var r = { errno: 1, stdout: '' };
    try { r = await exec(script); } catch (e) {}
    if (r && r.stdout && r.stdout.indexOf('__GONE__') >= 0) {
      var chk = { stdout: '' };
      try { chk = await exec('test ! -d ' + MODULE_DIR + ' && test ! -d ' + DATA_DIR + ' && echo gone'); } catch (e) {}
      ok = chk.stdout.trim() === 'gone';
    }
    S.uninstalling = false;
    if (!ok) {
      renderUninstallDialog();
      showMessage('卸载失败，请在 root 管理器中手动卸载');
      return;
    }
    var wrap = document.getElementById('uninstallWrap');
    if (wrap) wrap.hidden = true;
    if (uninstallTimer) { clearInterval(uninstallTimer); uninstallTimer = null; }
    showMessage('模块已彻底卸载，界面即将退出');
    setTimeout(function () { exitWebUi(); }, 1200);
  }

  async function openLink(url) {
    try {
      var safe = String(url).replace(/'/g, "'\\''");
      var r = await exec("am start -a android.intent.action.VIEW -d '" + safe + "' >/dev/null 2>&1");
      if (r.errno !== 0) toast('无法打开链接');
    } catch (e) {
      toast('无法打开链接');
    }
  }

  function pickBackgroundImage(file) {
    if (!file) return;
    var reader = new FileReader();
    reader.onload = function () {
      var img = new Image();
      img.onload = function () {
        try {
          var MAXDIM = 1600;
          var w = img.naturalWidth || img.width || 1;
          var h = img.naturalHeight || img.height || 1;
          var scale = Math.min(1, MAXDIM / Math.max(w, h));
          w = Math.max(1, Math.round(w * scale));
          h = Math.max(1, Math.round(h * scale));
          var c = document.createElement('canvas');
          c.width = w;
          c.height = h;
          c.getContext('2d').drawImage(img, 0, 0, w, h);
          var dataUrl = c.toDataURL('image/jpeg', 0.86);
          appearance.bgMode = 'Image';
          appearance.bgImageUri = dataUrl;
          if (!saveAppearance()) showMessage('背景图片保存失败（文件过大）');
          applyAppearance();
          if (tab === 'settings') renderActive();
        } catch (e) {
          toast('设置背景失败');
        }
      };
      img.onerror = function () { toast('无法读取这张图片'); };
      img.src = reader.result;
    };
    reader.onerror = function () { toast('无法读取图片'); };
    reader.readAsDataURL(file);
  }

  function renderGate() {
    var gate = document.getElementById('updateGate');
    var card = document.getElementById('gateCard');
    if (!gate || !card) return;
    if (U.phase === 'none') {
      gate.hidden = true;
      card.innerHTML = '';
      return;
    }
    gate.hidden = false;
    var h = '';
    if (U.phase === 'no_bridge') {
      h = '<div class="gate-title">请在 KernelSU 管理器中打开</div>' +
        '<div class="gate-text">当前页面不是在模块 WebUI 环境中打开的，无法执行 root 命令。</div>';
    } else if (U.phase === 'checking') {
      h = '<div class="gate-spinner"></div><div class="gate-title">正在检查更新…</div>' +
        '<div class="gate-text">Hyper Axn 需要保持为最新版本</div>';
    } else if (U.phase === 'available') {
      h = '<div class="gate-badge">发现新版本</div>' +
        '<div class="gate-version">' + esc(U.info && U.info.version ? U.info.version : '') + '</div>' +
        '<div class="gate-text">当前版本 ' + esc(U.localVer || '未知') + '，必须更新到最新版后才能继续使用。</div>' +
        '<button class="gate-btn" data-action="update-start">立即更新</button>';
    } else if (U.phase === 'downloading') {
      h = '<div class="gate-spinner"></div><div class="gate-title">正在下载更新包…</div>' +
        '<div class="gate-text">' + esc(U.info && U.info.version ? U.info.version : '') + '</div>';
    } else if (U.phase === 'installing') {
      h = '<div class="gate-spinner"></div><div class="gate-title">正在安装模块…</div>' +
        '<div class="gate-text">' + esc(U.info && U.info.version ? U.info.version : '') + '</div>';
    } else if (U.phase === 'reloading') {
      h = '<div class="gate-spinner"></div><div class="gate-title">正在热重载…</div>' +
        '<div class="gate-text">' + esc(U.info && U.info.version ? U.info.version : '') + ' 直接生效，无需重启手机</div>';
    } else if (U.phase === 'reloaded') {
      h = '<div class="gate-title">热重载完成</div>' +
        '<div class="gate-text">' + esc(U.info && U.info.version ? U.info.version : '') + ' 已生效，无需重启，正在刷新界面…</div>' +
        '<button class="gate-btn" data-action="update-reloadpage">立即刷新界面</button>';
    } else if (U.phase === 'installed') {
      h = '<div class="gate-title">更新已安装</div>' +
        '<div class="gate-text">' + esc(U.info && U.info.version ? U.info.version : '') + ' 已安装完成，重启手机后生效。</div>' +
        '<button class="gate-btn" data-action="update-reboot">立即重启手机</button>';
    } else if (U.phase === 'failed') {
      h = '<div class="gate-title">更新失败</div>' +
        '<div class="gate-error">' + esc(U.error || '未知错误') + '</div>' +
        '<button class="gate-btn" data-action="update-start">重试更新</button>';
    } else if (U.phase === 'check_failed') {
      h = '<div class="gate-title">检查更新失败</div>' +
        '<div class="gate-error">' + esc(U.error || '无法连接更新服务器') + '</div>' +
        '<button class="gate-btn" data-action="update-recheck">重试检测</button>' +
        '<button class="gate-btn secondary" data-action="update-offline">离线继续使用</button>';
    }
    card.innerHTML = h;
  }

  function updateUrlList(updateJsonUrl) {
    var urls = [];
    function add(u) {
      if (!u) return;
      if (urls.indexOf(u) < 0) urls.push(u);
    }
    if (updateJsonUrl && /^https:\/\//.test(updateJsonUrl)) add(updateJsonUrl);
    for (var i = 0; i < UPDATE_URLS.length; i++) add(UPDATE_URLS[i]);
    return urls;
  }

  function fetchJsonTimeout(url, ms) {
    return new Promise(function (resolve, reject) {
      var ctrl = new AbortController();
      var timer = setTimeout(function () { try { ctrl.abort(); } catch (e) {} }, ms);
      var sep = url.indexOf('?') >= 0 ? '&' : '?';
      fetch(url + sep + '_=' + Date.now(), { cache: 'no-store', signal: ctrl.signal })
        .then(function (res) {
          if (!res.ok) throw new Error('HTTP ' + res.status);
          return res.text();
        })
        .then(function (txt) {
          clearTimeout(timer);
          var j = JSON.parse(txt);
          if (!j || typeof j !== 'object') throw new Error('bad update.json');
          resolve(j);
        })
        .catch(function (e) {
          clearTimeout(timer);
          reject(e);
        });
    });
  }

  function shellFetchUpdate(url) {
    var safe = String(url).replace(/'/g, "'\\''");
    var script =
      'fetch_u() { ' +
      'if command -v curl >/dev/null 2>&1; then curl -fsSL --connect-timeout 5 --max-time 10 "$1" && return 0; fi; ' +
      'if command -v wget >/dev/null 2>&1; then wget -q -T 10 -O - "$1" && return 0; fi; ' +
      'for bb in /data/adb/ksu/bin/busybox /data/adb/magisk/busybox; do ' +
      '[ -x "$bb" ] && "$bb" wget -q -T 10 -O - "$1" && return 0; done; return 1; }; ' +
      "fetch_u '" + safe + "'";
    return exec(script);
  }

  async function fetchUpdateJson(urls) {
    var tasks = urls.map(function (u) {
      return fetchJsonTimeout(u, 7000).then(function (j) {
        if (!j || (!j.versionCode && !j.version)) throw new Error('bad update.json');
        return j;
      });
    });
    try {
      return await Promise.any(tasks);
    } catch (e) {}
    var fallbackUrls = urls.slice(0, 3);
    for (var i = 0; i < fallbackUrls.length; i++) {
      try {
        var r = await shellFetchUpdate(fallbackUrls[i]);
        if (r.errno === 0) {
          var m = r.stdout.match(/\{[\s\S]*\}/);
          if (m) {
            var j = JSON.parse(m[0]);
            if (j && (j.versionCode || j.version)) return j;
          }
        }
      } catch (e2) {}
    }
    throw new Error('无法连接更新服务器，请检查网络');
  }

  async function checkUpdate(manual) {
    manual = !!manual;
    try {
      var props = S.moduleProps || await readModuleProp();
      S.moduleProps = props;
      var localVer = props.version || '';
      var localCode = toIntOrNull(props.versionCode);
      if (localCode === null) localCode = parseVersionCode(localVer);
      // 之前刷入但还没重启的更新包（modules_update 里版本更高）：自动热重载，不等重启
      var pending0 = await readPropFile('/data/adb/modules_update/axn_lock/module.prop');
      var pending0Code = toIntOrNull(pending0.versionCode);
      if (pending0Code === null && pending0.version) pending0Code = parseVersionCode(pending0.version);
      if (pending0Code !== null && localCode !== null && pending0Code > localCode) {
        U.info = { version: pending0.version || '' };
        U.localVer = localVer;
        U.localCode = localCode;
        U.phase = 'reloading';
        renderGate();
        var hot0 = await hotReloadPending();
        if (hot0) {
          U.phase = 'reloaded';
          renderGate();
          setTimeout(function () { try { location.reload(); } catch (e) { exitWebUi(); } }, 1000);
          return;
        }
        // 热重载失败：继续走正常检查，通常会落到「已安装，重启后生效」
      }
      var urls = updateUrlList(props.updateJson || DEFAULT_UPDATE_URL);
      var remote = await fetchUpdateJson(urls);
      var remoteCode = toIntOrNull(remote.versionCode);
      if (remoteCode === null) remoteCode = parseVersionCode(remote.version);
      U.localVer = localVer;
      U.localCode = localCode;
      if (remoteCode > localCode) {
        U.info = remote;
        var pending = await readPropFile('/data/adb/modules_update/axn_lock/module.prop');
        var pendingCode = toIntOrNull(pending.versionCode);
        if (pendingCode === null && pending.version) pendingCode = parseVersionCode(pending.version);
        if (pendingCode !== null && pendingCode >= remoteCode) {
          U.phase = 'installed';
          renderGate();
          return;
        }
        U.phase = 'available';
        renderGate();
        if (manual) {
          // 设置页手动「检测新版本」：找到新版就直接强制下载、安装并热重载
          await doUpdate();
        }
        return;
      }
      U.phase = 'none';
      renderGate();
      if (manual) showMessage('已是最新版本' + (localVer ? ' ' + localVer : ''));
    } catch (e) {
      if (manual) {
        showMessage('检测新版本失败：' + ((e && e.message) ? e.message : '无法连接更新服务器'));
        return;
      }
      U.phase = 'check_failed';
      U.error = (e && e.message) ? e.message : '无法连接更新服务器';
      renderGate();
    }
  }

  function buildDownloadScript(url) {
    var safe = String(url).replace(/'/g, "'\\''");
    return [
      "URL='" + safe + "'",
      'TMP=/data/local/tmp/hyperaxn_update.zip',
      'rm -f "$TMP"',
      'DL=0',
      'if command -v curl >/dev/null 2>&1; then curl -fL --retry 2 --connect-timeout 15 --max-time 300 -o "$TMP" "$URL" >/dev/null 2>&1 && DL=1; fi;',
      'if [ "$DL" != 1 ] && command -v wget >/dev/null 2>&1; then wget -q -T 300 -O "$TMP" "$URL" >/dev/null 2>&1 && DL=1; fi;',
      'if [ "$DL" != 1 ]; then for bb in /data/adb/ksu/bin/busybox /data/adb/magisk/busybox; do [ -x "$bb" ] && "$bb" wget -q -T 300 -O "$TMP" "$URL" >/dev/null 2>&1 && DL=1 && break; done; fi;',
      'if [ "$DL" != 1 ] || [ ! -s "$TMP" ]; then echo __DL_FAIL__; exit 11; fi;',
      'if command -v unzip >/dev/null 2>&1; then if ! unzip -l "$TMP" 2>/dev/null | grep -q "module.prop"; then echo __BAD_ZIP__; exit 12; fi; fi;',
      'echo __DL_OK__'
    ].join('\n');
  }

  function buildInstallScript() {
    return [
      'TMP=/data/local/tmp/hyperaxn_update.zip',
      '[ -s "$TMP" ] || { echo __DL_FAIL__; exit 11; }',
      'KS=""',
      'for k in /data/adb/ksu/bin/ksud /data/adb/ksud/bin/ksud; do [ -x "$k" ] && KS="$k" && break; done;',
      'if [ -z "$KS" ] && command -v ksud >/dev/null 2>&1; then KS=$(command -v ksud); fi;',
      'OUT=""; RC=1;',
      'if [ -n "$KS" ]; then OUT=$("$KS" module install "$TMP" 2>&1); RC=$?;',
      'elif command -v magisk >/dev/null 2>&1; then OUT=$(magisk --install-module "$TMP" 2>&1); RC=$?;',
      'elif [ -x /data/adb/magisk/magisk ]; then OUT=$(/data/adb/magisk/magisk --install-module "$TMP" 2>&1); RC=$?;',
      'else echo __NO_INSTALLER__; exit 14; fi;',
      'echo "$OUT";',
      'if [ $RC -ne 0 ] || echo "$OUT" | grep -q "^- Error"; then echo __INSTALL_FAIL__; exit 13; fi;',
      'rm -f "$TMP";',
      'echo __INSTALL_OK__'
    ].join('\n');
  }

  var HOT_SCRIPT = '/data/adb/modules_update/axn_lock/hot_reload.sh';

  // 热重载：把刚装进 modules_update 的新版模块直接应用到运行中的模块目录并重启 lockd，
  // 不需要重启手机。脚本会把自己复制到 /data/local/tmp 再执行（要覆盖的目录里就有它自己）。
  // 新版 KernelSU 的「原生热安装」会在 ksud 安装时自己换好目录并跑完脚本，
  // 这时 modules_update 里已经没有脚本了 —— 检查 live 模块版本是否已到位即可。
  async function hotReloadPending() {
    try {
      var chk = await exec('test -f ' + HOT_SCRIPT + ' && echo __HAS__ || echo __NO__');
      var hasPending = ((chk && chk.stdout) || '').indexOf('__HAS__') >= 0;
      if (!hasPending) {
        var props = await readPropFile('/data/adb/modules/axn_lock/module.prop');
        var code = toIntOrNull(props.versionCode);
        if (code === null) code = parseVersionCode(props.version);
        var want = U.info ? toIntOrNull(U.info.versionCode) : null;
        if (want === null && U.info) want = parseVersionCode(U.info.version);
        return code !== null && want !== null && code >= want;
      }
      var r = await exec('sh ' + HOT_SCRIPT + ' 2>&1');
      return !!(r && r.stdout && r.stdout.indexOf('__HOT_OK__') >= 0);
    } catch (e) {
      return false;
    }
  }

  async function doUpdate() {
    var info = U.info;
    if (!info) return;
    var url = info.zipUrl || '';
    if (!/^https:\/\//.test(url)) {
      U.phase = 'failed';
      U.error = '更新地址无效';
      renderGate();
      return;
    }
    U.phase = 'downloading';
    U.error = '';
    renderGate();
    var r1;
    try {
      r1 = await exec(buildDownloadScript(url));
    } catch (e) {
      U.phase = 'failed';
      U.error = '下载失败：' + ((e && e.message) || '未知错误');
      renderGate();
      return;
    }
    var out1 = r1.stdout || '';
    if (out1.indexOf('__DL_OK__') < 0) {
      U.phase = 'failed';
      if (out1.indexOf('__BAD_ZIP__') >= 0) U.error = '更新包校验失败（不是有效的模块 zip）';
      else if (out1.indexOf('__DL_FAIL__') >= 0) U.error = '下载更新包失败，请检查网络后重试';
      else U.error = '下载失败：' + (r1.stderr || out1 || ('errno ' + r1.errno)).slice(-200);
      renderGate();
      return;
    }
    U.phase = 'installing';
    renderGate();
    var r2;
    try {
      r2 = await exec(buildInstallScript());
    } catch (e) {
      U.phase = 'failed';
      U.error = '安装失败：' + ((e && e.message) || '未知错误');
      renderGate();
      return;
    }
    var out2 = r2.stdout || '';
    if (out2.indexOf('__INSTALL_OK__') >= 0) {
      U.error = '';
      // v1.9.0 起：装完直接热重载生效，不用重启手机；失败再退回「重启后生效」
      U.phase = 'reloading';
      renderGate();
      var hotOk = await hotReloadPending();
      if (hotOk) {
        U.phase = 'reloaded';
        renderGate();
        setTimeout(function () { try { location.reload(); } catch (e) { exitWebUi(); } }, 1500);
        return;
      }
      U.phase = 'installed';
      renderGate();
      return;
    }
    U.phase = 'failed';
    if (out2.indexOf('__NO_INSTALLER__') >= 0) U.error = '找不到 ksud / magisk，无法自动安装，请到 KernelSU 手动刷入';
    else {
      var tail = out2.trim().split('\n').slice(-4).join(' ');
      U.error = '模块安装失败' + (tail ? ('：' + tail) : '');
    }
    renderGate();
  }

  async function rebootPhone() {
    try { await exec('svc power reboot 2>/dev/null || reboot 2>/dev/null'); } catch (e) {}
  }

  function switchTab(newTab) {
    if (tab === newTab && !showAbout) {
      var sc = document.querySelector('#page-' + tab + ' .scroll');
      if (sc && sc.scrollTop > 0) sc.scrollTo({ top: 0, behavior: 'smooth' });
      return;
    }
    tab = newTab;
    showAbout = false;
    try { history.pushState({ tab: tab, about: false }, ''); } catch (e) {}
    if (newTab === 'log') {
      S.logBusy = true;
      S.logLines = [];
      renderActive();
      reloadLog();
      return;
    }
    if (newTab === 'apps' && !S.apps && !S.appsLoading) {
      renderActive();
      loadApps(false);
      return;
    }
    renderActive();
  }

  function openAbout() {
    showAbout = true;
    try { history.pushState({ tab: 'settings', about: true }, ''); } catch (e) {}
    renderActive();
  }

  async function initAppData() {
    try {
      var r = await exec('id -u');
      S.root = (r.stdout || '').trim() === '0' ? 'granted' : 'denied';
    } catch (e) {
      S.root = 'denied';
    }
    S.moduleProps = await readModuleProp();
    if (S.root === 'granted') {
      try { S.device = await loadDeviceInfo(); } catch (e) { S.device = null; }
      try { S.state = await loadModuleState(); } catch (e) { S.state = defaultState(); }
    }
    S.loading = false;
    if (S.state && !S.state.version && S.moduleProps && S.moduleProps.version) S.state.version = S.moduleProps.version;
    renderActive();
  }

  async function onPopState(e) {
    var st = e.state;
    if (st && typeof st === 'object') {
      tab = st.tab || 'home';
      showAbout = !!st.about;
    } else {
      tab = 'home';
      showAbout = false;
    }
    if (tab === 'log') {
      S.logBusy = true;
      S.logLines = [];
      renderActive();
      reloadLog();
      return;
    }
    if (tab === 'apps' && !S.apps && !S.appsLoading) {
      renderActive();
      loadApps(false);
      return;
    }
    renderActive();
  }

  function setupEvents() {
    document.addEventListener('click', function (e) {
      var navBtn = e.target.closest ? e.target.closest('#nav .nav-item') : null;
      if (navBtn) {
        switchTab(navBtn.getAttribute('data-tab'));
        return;
      }
      var el = e.target.closest ? e.target.closest('[data-action]') : null;
      if (!el) return;
      var act = el.getAttribute('data-action');
      if (act === 'toggle-lock') toggleFlag(P.LOCK_ENABLED, !(S.state && S.state.lockEnabled));
      else if (act === 'toggle-keep') toggleFlag(P.KEEP_ORIENT_LOCK, !(S.state && S.state.keepOrientLock));
      else if (act === 'toggle-debug') toggleFlag(P.DEBUG_FLAG, !(S.state && S.state.debug));
      else if (act === 'toggle-force-fps') {
        var on = !(S.state && S.state.forceFps > 0);
        var fps = on ? (((S.state && S.state.supportedFps && S.state.supportedFps[0]) || 120)) : 0;
        setForceFps(fps);
      } else if (act === 'set-force-fps') {
        setForceFps(parseInt(el.getAttribute('data-fps'), 10) || 0);
      } else if (act === 'toggle-diehot') setFpsDiehot(!(S.state && S.state.fpsDiehot));
      else if (act === 'toggle-cloud-guard') toggleCloudGuard(!(S.state && S.state.cloudGuard));
      else if (act === 'restart-lockd') doRestartLockd();
      else if (act === 'refresh-home') refreshState();
      else if (act === 'set-filter') {
        appsUi.filter = el.getAttribute('data-filter') || 'User';
        var chips = document.querySelectorAll('.chip[data-filter]');
        for (var i = 0; i < chips.length; i++) chips[i].classList.toggle('active', chips[i].getAttribute('data-filter') === appsUi.filter);
        renderAppsBody();
      } else if (act === 'clear-query') {
        appsUi.query = '';
        var inp = document.getElementById('appsSearch');
        if (inp) inp.value = '';
        var clr = document.getElementById('appsClear');
        if (clr) clr.hidden = true;
        renderAppsBody();
      } else if (act === 'reload-apps') {
        if (!S.appsLoading) loadApps(true);
      } else if (act === 'remove-game') {
        removeGame(el.getAttribute('data-pkg'), parseInt(el.getAttribute('data-uid'), 10));
      } else if (act === 'edit-game' || act === 'pick-app') {
        var pkg = el.getAttribute('data-pkg');
        var uid = parseInt(el.getAttribute('data-uid'), 10);
        if (uid !== uid) uid = 0;
        var games = (S.state && S.state.games) || [];
        if (act === 'edit-game') {
          appsUi.editing = { pkg: pkg, uid: uid };
          renderSheet();
        } else if (configFor(games, pkg, uid)) {
          appsUi.editing = { pkg: pkg, uid: uid };
          renderSheet();
        } else {
          pickApp(pkg, uid);
        }
      } else if (act === 'set-direction') {
        var dir = parseInt(el.getAttribute('data-dir'), 10);
        var dpkg = el.getAttribute('data-pkg');
        var duid = parseInt(el.getAttribute('data-uid'), 10);
        appsUi.editing = null;
        renderSheet();
        setGameDirection(dpkg, duid, dir);
      } else if (act === 'close-sheet') {
        appsUi.editing = null;
        renderSheet();
      } else if (act === 'reload-log') {
        if (!S.logBusy) reloadLog();
      } else if (act === 'export-log') doExportLog();
      else if (act === 'set-theme') {
        appearance.themeMode = el.getAttribute('data-value') || 'FollowSystem';
        saveAppearance();
        applyAppearance();
        renderActive();
      } else if (act === 'set-bgmode') {
        var mode = el.getAttribute('data-value');
        if (mode === 'Image') {
          var picker = document.getElementById('bgPicker');
          if (picker) picker.click();
        } else {
          appearance.bgMode = mode || 'None';
          saveAppearance();
          applyAppearance();
          renderActive();
        }
      } else if (act === 'pick-bg-image') {
        var picker2 = document.getElementById('bgPicker');
        if (picker2) picker2.click();
      } else if (act === 'toggle-blur') {
        appearance.blurEnabled = !appearance.blurEnabled;
        saveAppearance();
        applyAppearance();
        renderActive();
      } else if (act === 'toggle-bar-blur') {
        appearance.barBlur = !appearance.barBlur;
        saveAppearance();
        applyAppearance();
        renderActive();
      } else if (act === 'open-about') openAbout();
      else if (act === 'about-back') {
        try { history.back(); } catch (e) { showAbout = false; renderActive(); }
      } else if (act === 'open-uninstall') openUninstallDialog();
      else if (act === 'uninstall-dismiss') closeUninstallDialog();
      else if (act === 'uninstall-confirm') doUninstall();
      else if (act === 'open-link') openLink(el.getAttribute('data-url'));
      else if (act === 'check-new-version') {
        if (!versionCheckBusy) {
          versionCheckBusy = true;
          showMessage('正在检测新版本…');
          checkUpdate(true).then(function () { versionCheckBusy = false; }, function () { versionCheckBusy = false; });
        }
      }
      else if (act === 'update-start') doUpdate();
      else if (act === 'update-reboot') rebootPhone();
      else if (act === 'update-reloadpage') { try { location.reload(); } catch (e) { exitWebUi(); } }
      else if (act === 'update-recheck') {
        U.phase = 'checking';
        U.error = '';
        renderGate();
        checkUpdate();
      } else if (act === 'update-offline') {
        U.phase = 'none';
        renderGate();
        renderActive();
      }
    });

    document.addEventListener('input', function (e) {
      var t = e.target;
      if (!t) return;
      if (t.id === 'appsSearch') {
        appsUi.query = t.value;
        var clr = document.getElementById('appsClear');
        if (clr) clr.hidden = !t.value;
        renderAppsBody();
        return;
      }
      if (t.getAttribute && t.getAttribute('data-slider')) {
        var key = t.getAttribute('data-slider');
        var val = parseFloat(t.value);
        if (!isFinite(val)) return;
        appearance[key] = val;
        applyAppearance();
        var label = document.querySelector('[data-slider-label="' + key + '"]');
        if (label) label.textContent = sliderText(key, val);
        var min = parseFloat(t.min);
        var max = parseFloat(t.max);
        var pct = ((val - min) / (max - min)) * 100;
        t.style.setProperty('--fill', Math.max(0, Math.min(100, pct)).toFixed(2) + '%');
        saveAppearance();
      }
    });

    document.addEventListener('change', function (e) {
      var t = e.target;
      if (t && t.id === 'bgPicker') {
        var f = t.files && t.files[0];
        if (f) pickBackgroundImage(f);
        t.value = '';
      }
    });

    window.addEventListener('popstate', onPopState);

    if (window.matchMedia) {
      var mq = window.matchMedia('(prefers-color-scheme: dark)');
      var onChange = function () {
        if (appearance.themeMode === 'FollowSystem' && S.systemDark === null) applyAppearance();
      };
      if (mq.addEventListener) mq.addEventListener('change', onChange);
      else if (mq.addListener) mq.addListener(onChange);
    }
  }

  async function init() {
    setupEvents();
    applyAppearance();
    try {
      if (history.state && typeof history.state === 'object') {
        tab = history.state.tab || 'home';
        showAbout = !!history.state.about;
      } else {
        history.replaceState({ tab: 'home', about: false }, '');
      }
    } catch (e) {}
    updateNav();

    if (!hasKsu) {
      U.phase = 'no_bridge';
      renderGate();
      return;
    }

    U.phase = 'checking';
    renderGate();
    loadSystemDark();

    var initTask = initAppData();
    var checkTask = (async function () {
      try {
        var props = await readModuleProp();
        if (!S.moduleProps) S.moduleProps = props;
      } catch (e) {}
      await checkUpdate();
    })();

    await initTask;
    if (S.state && !S.state.version && S.moduleProps && S.moduleProps.version) S.state.version = S.moduleProps.version;
    renderActive();
    if (tab === 'log') { S.logBusy = true; S.logLines = []; renderActive(); reloadLog(); }
    if (tab === 'apps' && !S.apps && !S.appsLoading) loadApps(false);
    await checkTask;
  }

  init();
})();
