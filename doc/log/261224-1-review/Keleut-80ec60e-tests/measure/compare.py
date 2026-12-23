import ctypes, struct, random, math
lib=ctypes.CDLL('./rtcore.so')
f=lib.krt_f64_show_bits
f.argtypes = [ctypes.c_uint64,ctypes.c_void_p]
f.restype = ctypes.c_size_t
buf=ctypes.create_string_buffer(32)
def expected(x):
    if math.isnan(x):return "nan"
    if not math.isfinite(x):return "-inf" if x<0 else "inf"
    if x.is_integer() and abs(x)<1.e16:return format(x,'.1f')
    for i in range(1,18):
        v = format(x,f'.{i}g')
        if float(v)==x:
            if 'e' in v:
                a,b=v.split('e')
                return a+'e'+str(int(b))
            return v if '.' in v else v+'.0'
def test(bits):
    x=struct.unpack('>d',struct.pack('>Q',bits))[0]
    y=expected(x)
    l=f(bits,buf)
    s=buf.value.decode()
    assert l==len(s) and s==y,(hex(bits),x,s,y)
r=random.Random(18)
N=0
for e in range(2048):
    for m in [0,1,2,3,2**52-1,2**52-2,2**51,2**51-1]:
        for sign in range(2):
            test((sign<<63)+(e<<52)+m)
            N+=1
for i in range(100000):
    test(r.getrandbits(64))
    N+=1
print("Passed", N)
