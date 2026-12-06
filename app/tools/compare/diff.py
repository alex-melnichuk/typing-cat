# Per-pixel diff of js/*.png vs rs/*.png; writes side-by-side images (js | rs | diff) to diff/.
import sys,os
from PIL import Image
import numpy as np
os.makedirs('diff',exist_ok=True)
for f in sorted(os.listdir('js')):
    a=np.asarray(Image.open('js/'+f).convert('RGB')).astype(int); 
    if not os.path.exists('rs/'+f): print(f,'missing rs'); continue
    b=np.asarray(Image.open('rs/'+f).convert('RGB')).astype(int)
    d=np.abs(a-b).max(axis=2)
    big=(d>40).sum(); mid=((d>12)&(d<=40)).sum()
    print(f"{f:16s} mean={d.mean():.3f} >12:{mid:5d} >40:{big:5d}")
    v=np.zeros_like(a); v[...,0]=np.clip(d*4,0,255); v[...,1]=a.mean(axis=2)//3; v[...,2]=v[...,1]
    Image.fromarray(np.concatenate([a,b,v],axis=1).astype('uint8')).save('diff/'+f)
