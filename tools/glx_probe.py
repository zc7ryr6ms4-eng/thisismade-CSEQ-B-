import ctypes, sys
X=ctypes.cdll.LoadLibrary("libX11.so.6"); GL=ctypes.cdll.LoadLibrary("libGL.so.1")
X.XOpenDisplay.restype=ctypes.c_void_p; X.XOpenDisplay.argtypes=[ctypes.c_char_p]
d=X.XOpenDisplay(None)
if not d: print("no display"); sys.exit(1)
GL.glXChooseFBConfig.restype=ctypes.POINTER(ctypes.c_void_p)
GL.glXChooseFBConfig.argtypes=[ctypes.c_void_p,ctypes.c_int,ctypes.POINTER(ctypes.c_int),ctypes.POINTER(ctypes.c_int)]
# baseview-Attribute
GLX_X_RENDERABLE=0x8012;GLX_DRAWABLE_TYPE=0x8010;GLX_WINDOW_BIT=1;GLX_RENDER_TYPE=0x8011;GLX_RGBA_BIT=1;GLX_X_VISUAL_TYPE=0x22;GLX_TRUE_COLOR=0x8002
R,G,B,A,DEP,ST,DB=8,9,10,11,12,13,5;SRGB=0x20B2
def test(attrs):
  arr=(ctypes.c_int*(len(attrs)+1))(*attrs,0); n=ctypes.c_int(0)
  GL.glXChooseFBConfig(d,0,arr,ctypes.byref(n)); return n.value
base=[GLX_X_RENDERABLE,1,GLX_DRAWABLE_TYPE,GLX_WINDOW_BIT,GLX_RENDER_TYPE,GLX_RGBA_BIT,GLX_X_VISUAL_TYPE,GLX_TRUE_COLOR,R,8,G,8,B,8,DEP,24,ST,8,DB,1]
print("ohne alpha/srgb",test(base)); print("+alpha",test(base+[A,8])); print("+alpha+srgb",test(base+[A,8,SRGB,1]))
