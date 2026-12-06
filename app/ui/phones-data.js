/* Headphone models for the cat (worn while music plays). Shared by both engines:
   cat-engine.js reads window.MURCHYK_PHONES, the native engine includes this file and parses the JSON array.
   Keep the array strict JSON (quoted keys, no trailing commas, no comments inside it).
   Fields: r cup radius, oval height/width, rect rounded-rectangle cups, depth shell depth, cushT cushion thickness,
   yoke fork + slider (slider length), band "single" | "double" | "knit", bandR band radius, pad cushion under the band,
   cable / coil, mic, led ring, logo "paw" | "ring" | "grille", crown knob, catEars on the band, fluffy earmuffs,
   dj one cup swung back, zb band plane (z; negative = behind the ears), yc/zc where the cup sits on the head,
   sink how far the cushion presses in, kind "walkman" = the simple foam model, col colors by part. */
window.MURCHYK_PHONES = [
  {"id":"studio","name":"Studio","r":0.27,"oval":1.12,"depth":0.11,"yoke":true,"band":"single","bandR":0.035,"pad":0.055,"cable":true,"logo":"paw",
   "col":{"shell":"#1d1d20","cap":"#9aa0a6","ring":"#c9ccd1","cushion":"#2b2a2e","fabric":"#3a3a40","metal":"#c9ccd1","screw":"#6b6e68","band":"#c9ccd1","pad":"#1d1d20","seam":"#e8647a","logo":"#e8647a","cable":"#1d1d20"}},
  {"id":"wood","name":"Retro wood","r":0.28,"depth":0.13,"yoke":true,"band":"single","bandR":0.03,"pad":0.06,"cable":true,"logo":"ring",
   "col":{"shell":"#7a4a2a","cap":"#a0683e","ring":"#d9c27a","cushion":"#c98d5a","fabric":"#5a3a22","metal":"#d9dbe0","screw":"#b8a060","band":"#d9dbe0","pad":"#c98d5a","seam":"#f4e2c4","logo":"#d9c27a","cable":"#7a4a2a"}},
  {"id":"gamer","name":"Gamer RGB","r":0.3,"oval":1.1,"rect":true,"depth":0.14,"band":"double","bandR":0.05,"pad":0.06,"mic":true,"led":true,"logo":"paw",
   "col":{"shell":"#1d1d20","cap":"#2e2e34","cushion":"#2b2a2e","fabric":"#444444","band":"#1d1d20","accent":"#e8647a","pad":"#2e2e34","seam":"#7fe0e8","led":"#e8647a","logo":"#7fe0e8","mic":"#3a3a40","micTip":"#e8647a"}},
  {"id":"kids","name":"Kids with cat ears","r":0.26,"depth":0.1,"band":"single","bandR":0.055,"pad":0.05,"catEars":true,"logo":"paw",
   "col":{"shell":"#f6a6b8","cap":"#ffffff","ring":"#ffffff","cushion":"#8fd6c4","fabric":"#c8efe6","band":"#f6a6b8","pad":"#8fd6c4","seam":"#ffffff","logo":"#f07aa0"}},
  {"id":"aviator","name":"Aviator headset","r":0.3,"oval":1.25,"depth":0.15,"yoke":true,"band":"single","bandR":0.04,"pad":0.065,"cable":true,"coil":true,"mic":true,"logo":"ring",
   "col":{"shell":"#5b6a3a","cap":"#4a572f","ring":"#2b2a2e","cushion":"#1d1d20","fabric":"#333333","metal":"#2b2a2e","screw":"#9aa0a6","band":"#2b2a2e","pad":"#8a5a3a","seam":"#d9b48a","logo":"#f2c94c","cable":"#1d1d20","mic":"#1d1d20","micTip":"#2b2a2e"}},
  {"id":"hifi","name":"Hi-Fi open-back","r":0.29,"depth":0.09,"yoke":true,"band":"double","bandR":0.04,"pad":0.05,"cable":true,"logo":"grille",
   "col":{"shell":"#b9bec4","cap":"#2b2a2e","ring":"#e3e6ea","cushion":"#7a2635","fabric":"#4a1820","metal":"#e3e6ea","screw":"#6b6e68","band":"#b9bec4","accent":"#2b2a2e","pad":"#8a5a3a","seam":"#2b2a2e","logo":"#6b6e68","cable":"#b9bec4"}},
  {"id":"premium","name":"Premium white","r":0.27,"oval":1.2,"rect":true,"depth":0.12,"band":"double","bandR":0.035,"pad":0.07,"crown":true,
   "col":{"shell":"#eceae4","cap":"#f8f7f3","ring":"#c9ccd1","cushion":"#d6d3cb","fabric":"#bdb9b0","band":"#c9ccd1","accent":"#c9ccd1","pad":"#e2e0da","seam":"#c9ccd1"}},
  {"id":"vintage","name":"70s foam","r":0.22,"depth":0.04,"cushT":0.1,"yoke":true,"slider":0.1,"band":"single","bandR":0.02,"cable":true,"logo":"ring",
   "col":{"shell":"#c9ccd1","cap":"#e3e6ea","ring":"#9aa0a6","cushion":"#f08a24","fabric":"#f4a24c","metal":"#c9ccd1","screw":"#9aa0a6","band":"#c9ccd1","logo":"#f08a24","cable":"#9aa0a6"}},
  {"id":"dj","name":"DJ","r":0.28,"depth":0.12,"yoke":true,"band":"single","bandR":0.04,"pad":0.055,"cable":true,"coil":true,"logo":"ring","led":true,"dj":true,"zb":-0.2,
   "col":{"shell":"#1d1d20","cap":"#2e2e34","ring":"#f2b25c","cushion":"#2b2a2e","fabric":"#444444","metal":"#9aa0a6","screw":"#f2b25c","band":"#1d1d20","pad":"#2e2e34","seam":"#f2b25c","logo":"#f2b25c","led":"#f2b25c","cable":"#1d1d20"}},
  {"id":"winter","name":"Winter earmuffs","r":0.27,"fluffy":true,"band":"knit",
   "col":{"cup":"#fbf7ee","cup2":"#efe8da","band":"#d94a4a","band2":"#fbf7ee"}},
  {"id":"walkman","name":"Walkman foam","kind":"walkman",
   "col":{"band":"#c9ccd1","cushion":"#f08a24"}}
];
