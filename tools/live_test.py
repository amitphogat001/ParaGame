"""Starts the finished game, plays it with key presses sent to its own window, and photographs it."""
import ctypes as C, ctypes.wintypes as WT, os, struct, subprocess, sys, time, zlib
u, g, k = C.windll.user32, C.windll.gdi32, C.windll.kernel32
u.SetProcessDPIAware()
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
shots = os.path.join(root, 'shots'); os.makedirs(shots, exist_ok=True)
for f, r, a in [(u.PostMessageW, WT.BOOL, [WT.HWND, WT.UINT, WT.WPARAM, WT.LPARAM]), (u.GetWindowDC, WT.HDC, [WT.HWND]), (u.PrintWindow, WT.BOOL, [WT.HWND, WT.HDC, WT.UINT]),
    (g.CreateCompatibleDC, WT.HDC, [WT.HDC]), (g.CreateCompatibleBitmap, WT.HBITMAP, [WT.HDC, C.c_int, C.c_int]), (g.SelectObject, WT.HGDIOBJ, [WT.HDC, WT.HGDIOBJ]),
    (g.GetDIBits, C.c_int, [WT.HDC, WT.HBITMAP, WT.UINT, WT.UINT, C.c_void_p, C.c_void_p, WT.UINT])]: f.restype, f.argtypes = r, a
env = dict(os.environ, DROPZONE_DATA=shots)
t0 = time.time()
p = subprocess.Popen([os.path.join(root, 'DropZone.exe')], env=env)
h = 0
def find(w, _):
    global h
    pid = WT.DWORD(); u.GetWindowThreadProcessId(w, C.byref(pid))
    if pid.value == p.pid and u.IsWindowVisible(w): h = w
    return True
cb = C.WINFUNCTYPE(WT.BOOL, WT.HWND, WT.LPARAM)(find)
while not h and time.time() - t0 < 10: u.EnumWindows(cb, 0); time.sleep(.05)
print(f'window after {time.time()-t0:.2f} s'); time.sleep(2)
def key(vk, sc, down):
    l = 1 | sc << 16 | (0 if down else 0xC0000000)
    u.PostMessageW(h, 0x100 if down else 0x101, vk, l if l < 2**31 else l - 2**32)
def tap(vk, sc): key(vk, sc, True); time.sleep(.08); key(vk, sc, False); time.sleep(.15)
def snap(name):
    r = WT.RECT(); u.GetWindowRect(h, C.byref(r)); w, ht = r.right - r.left, r.bottom - r.top
    dc = u.GetWindowDC(h); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, ht); g.SelectObject(m, b); u.PrintWindow(h, m, 2)
    head = struct.pack('<IiiHHIIiiII', 40, w, -ht, 1, 32, 0, 0, 0, 0, 0, 0); buf = C.create_string_buffer(w * ht * 4)
    g.GetDIBits(m, b, 0, ht, buf, C.create_string_buffer(head, 40), 0); px = bytearray(buf.raw)
    px[0::4], px[2::4] = px[2::4], px[0::4]; px[3::4] = b'\xff' * (w * ht)
    raw = b''.join(b'\0' + bytes(px[y*w*4:(y+1)*w*4]) for y in range(ht))
    ch = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(os.path.join(shots, name), 'wb').write(b'\x89PNG\r\n\x1a\n' + ch(b'IHDR', struct.pack('>IIBBBBB', w, ht, 8, 6, 0, 0, 0)) + ch(b'IDAT', zlib.compress(raw, 1)) + ch(b'IEND', b''))
try:
    tap(0x46, 0x21); time.sleep(.6)
    tap(0x28, 0x150); tap(0x27, 0x14D); tap(0x27, 0x14D); snap('live_menu.png')
    tap(0x0D, 0x1C); time.sleep(2)
    key(0x27, 0x14D, True); time.sleep(.35); key(0x27, 0x14D, False)
    key(0x20, 0x39, True); time.sleep(4); snap('live_play.png'); key(0x20, 0x39, False)
    u.MoveWindow(h, 60, 40, 1000, 760, True); time.sleep(.6)
    tap(0x50, 0x19); snap('live_pause.png')
    def memory():
        out = subprocess.run(['tasklist', '/fi', f'PID eq {p.pid}', '/fo', 'csv', '/nh'], capture_output=True, text=True).stdout
        return int(''.join(c for c in out.strip().split('","')[-1] if c.isdigit())) // 1024
    seen = [memory()]
    for i in range(60): u.MoveWindow(h, 60, 40, 700 + i * 25, 500 + i * 15, True); time.sleep(.04)
    time.sleep(1); seen.append(memory())
    for i in range(60): u.MoveWindow(h, 60, 40, 710 + i * 25, 505 + i * 15, True); time.sleep(.04)
    time.sleep(1); seen.append(memory())
    tap(0x50, 0x19)
    for _ in range(3): time.sleep(3); seen.append(memory())
    print('memory in MB (small window, after 60 resizes, after 60 more, then every 3 s):', seen)
    snap('live_end.png'); tap(0x1B, 0x01); time.sleep(.5); tap(0x51, 0x10); time.sleep(.3)
    tap(0x1B, 0x01); time.sleep(1)
    print('Esc on the main screen closes the game:', p.poll() is not None, 'exit code', p.poll())
finally:
    if p.poll() is None: p.terminate()
