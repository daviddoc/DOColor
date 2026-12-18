import base64
R=lambda p:open(p,encoding='utf-8').read()
font=base64.b64encode(open('assets/archivo-latin-wdth-normal.woff2','rb').read()).decode()
face="@font-face{font-family:'Archivo Variable';font-style:normal;font-weight:100 900;font-stretch:62% 125%;src:url(data:font/woff2;base64,FONTDATA) format('woff2');}\n".replace('FONTDATA',font)
css=R('src/styles.css').replace('/*FONTFACE*/',face)
js=R('src/color.js')+'\n'+R('src/palette.js')+'\n'+R('src/picker.js')+'\n'+R('src/ui.js')+'\n'+R('src/tabs.js')
html=R('src/template.html').replace('/*CSS*/',css).replace('/*JS*/',js)
import urllib.parse
html=html.replace('ICONDATA',urllib.parse.quote(open('icons/desktop.svg').read().replace('\n','')))
open('DOColor.html','w',encoding='utf-8').write(html)
print(len(html)//1024,'KB')

import shutil,os
os.makedirs('app/dist',exist_ok=True)
shutil.copy('DOColor.html','app/dist/index.html')
