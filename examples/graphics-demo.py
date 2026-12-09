import sys, zlib, struct, base64, math, time
# Usage: python3 graphics-demo.py img|tek|regis   (Kitty, iTerm2, Sixel / Tektronix 4014 / ReGIS)
w=sys.stdout.buffer.write
def png(wd,ht,px):
    raw=b''.join(b'\0'+bytes(px[y*wd*3:(y+1)*wd*3]) for y in range(ht))
    def ch(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
    return b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',wd,ht,8,2,0,0,0))+ch(b'IDAT',zlib.compress(raw))+ch(b'IEND',b'')
mode=sys.argv[1]
if mode=='img':
    W,H=240,120; px=[]
    for y in range(H):
        for x in range(W):
            px+= [int(255*x/W), int(255*y/H), 200]
    b=base64.b64encode(png(W,H,px)).decode()
    w("Kitty:\n".encode())
    chunks=[b[i:i+4096] for i in range(0,len(b),4096)]
    for i,c in enumerate(chunks):
        m=1 if i<len(chunks)-1 else 0
        hdr='a=T,f=100,q=2,' if i==0 else ''
        w(f"\x1b_G{hdr}m={m};{c}\x1b\\".encode())
    w(b"\niTerm2:\n")
    w(f"\x1b]1337;File=inline=1;width=20:{b}\x07\n".encode())
    w(b"Sixel:\n\x1bPq#1;2;100;60;0#2;2;0;60;100")
    for band in range(10):
        w(b"#1" + b"!80~" + b"#2" + b"!80~" + b"-")
    w(b"\x1b\\\n")
elif mode=='tek':
    def addr(x,y):
        return bytes([0x20|(y>>5),0x60|(y&31),0x20|(x>>5),0x40|(x&31)])
    w(b"\x1b[?38h\x1b\x0c")
    w(b"\x1d"+addr(50,380)+addr(50,40)+addr(980,40))
    w(b"\x1d")
    for i in range(0,400):
        x=50+i*930//400; y=210+int(150*math.sin(i/400*4*math.pi)*math.exp(-i/300))
        w(addr(x,y))
    w(b"\x1f"); w(b"\x1d"+addr(400,700)+addr(400,700)+b"\x1f"+b"damped sine - Tektronix 4014")
    w(b"\x1b\x03")
elif mode=='regis':
    w(b"\x1bP0pS(E)W(I(C))P[400,240]C[+150,+0]W(I(Y))P[250,240]V[550,240]P[400,90]V[400,390]W(I(M))P[300,60]T'ReGIS demo'\x1b\\\n")
sys.stdout.flush()
