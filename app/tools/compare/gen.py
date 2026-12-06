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
}
for k,v in S.items():
    v.update({'seed':7,'bg':'#ff00ff','sleepMs':25000,'zoom':1,'frameMs':16,'w':300,'h':312})
    json.dump(v,open(f'{k}.json','w'))
print(' '.join(S))
