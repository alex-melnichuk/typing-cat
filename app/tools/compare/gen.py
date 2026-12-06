# Writes the comparison scenarios (<name>.json) used by run.sh for both renderers.
import json,sys,os
S={
 'idle':   {'steps':[{'at':0,'shot':'idle0'},{'at':800,'shot':'idle800'}]},
 'coats':  {'steps':[{'at':0,'calls':[['setCoat','orange']]},{'at':300,'shot':'orange'},{'at':310,'calls':[['setCoat','calico']]},{'at':400,'shot':'calico'},
                     {'at':410,'calls':[['setCoat','siamese']]},{'at':500,'shot':'siamese'},{'at':510,'calls':[['setCoat','mottled']]},{'at':600,'shot':'mottled'},
                     {'at':610,'calls':[['setCoat','tabby']]},{'at':700,'shot':'tabby'}]},
 'typing': {'steps':[{'at':200,'calls':[['keyDown','KeyA','a']]},{'at':232,'shot':'strike'},{'at':300,'shot':'held'},{'at':320,'calls':[['keyUp','KeyA']]},
                     {'at':400,'calls':[['keyDown','KeyL','л']]},{'at':500,'shot':'held_l'},{'at':520,'calls':[['keyUp','KeyL'],['keyDown','Space',' ']]},{'at':700,'shot':'space'}]},
 'mouse':  {'steps':[{'at':100,'calls':[['pointer',-0.6,0.2],['mouseMoved',30,10]]},{'at':200,'calls':[['mouseMoved',-20,5],['mouseButton',True]]},{'at':500,'shot':'mouse'},
                     {'at':520,'calls':[['wheel',1]]},{'at':600,'shot':'wheel'}]},
 'sleep':  {'steps':[{'at':100,'calls':[['sleep']]},{'at':3000,'shot':'sleep'}]},
 'pet':    {'steps':[{'at':100,'calls':[['pet',True]]},{'at':700,'shot':'pet'}]},
 'outline':{'steps':[{'at':0,'calls':[['setOutline',{'on':True,'color':'#22231f','width':2}]]},{'at':300,'shot':'outline'}]},
 'lick':   {'steps':[{'at':100,'calls':[['act','lick']]},{'at':1500,'shot':'lick'}]},
 'look':   {'steps':[{'at':100,'calls':[['pointer',0.7,-0.6]]},{'at':900,'shot':'look'}]},
 'music':  {'steps':[{'at':100,'calls':[['music',True,0.3]]},{'at':160,'shot':'hp_drop'},{'at':1200,'shot':'hp_quiet'},
                     {'at':1210,'calls':[['music',True,0.9]]},{'at':2400,'shot':'dance_a'},{'at':2680,'shot':'dance_b'},
                     {'at':2700,'calls':[['setCoat','orange']]},{'at':2820,'shot':'dance_orange'},
                     {'at':2830,'calls':[['keyDown','KeyA','a']]},{'at':3000,'calls':[['keyUp','KeyA']]},{'at':3200,'shot':'dance_typing'},
                     {'at':3300,'calls':[['music',False,0]]},{'at':3550,'shot':'hp_spread'},{'at':3950,'shot':'hp_fade'},{'at':4500,'shot':'hp_off'}]},
}
IDS=['studio','wood','gamer','kids','aviator','hifi','premium','vintage','dj','winter','walkman']
st=[{'at':50,'calls':[['music',True,0.3]]}]
for i,pid in enumerate(IDS):
    st.append({'at':100+i*1500,'calls':[['setPhones',pid]]}); st.append({'at':100+i*1500+1300,'shot':'ph_'+pid})
S['phones']={'steps':st}
S['cable']={'steps':[{'at':50,'calls':[['music',True,0.3],['setPhones','studio']]},{'at':900,'shot':'cab_rest'},
  {'at':1000,'calls':[['pointer',-0.8,0.3],['mouseMoved',40,10]]},{'at':1300,'calls':[['mouseMoved',-30,5]]},{'at':1700,'shot':'cab_mouse'},
  {'at':1710,'calls':[['setPhones','aviator']]},{'at':1750,'calls':[['mouseMoved',30,5]]},{'at':2000,'shot':'cab_mouse_coil'},
  {'at':2010,'calls':[['pointer',0.8,-0.5]]},{'at':4500,'shot':'cab_look'}]}
for k,v in S.items():
    v.update({'seed':7,'bg':'#ff00ff','sleepMs':25000,'zoom':1,'frameMs':16,'w':300,'h':312})
    json.dump(v,open(f'{k}.json','w'))
print(' '.join(S))
