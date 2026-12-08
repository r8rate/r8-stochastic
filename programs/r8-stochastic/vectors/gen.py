import hashlib, json, sys
H=lambda b: hashlib.sha256(b).digest()
def leaf(e): return H(b'\x00'+e['receiver']+e['mint']+e['balance'].to_bytes(8,'little')+e['released'].to_bytes(8,'little'))
def node(a,b): lo,hi=sorted([a,b]); return H(b'\x01'+lo+hi)
def build(entries):
    keys=[(e['receiver'],e['mint']) for e in entries]
    assert len(set(keys))==len(keys)
    leaves=sorted(leaf(e) for e in entries)
    if not leaves: return H(b''),{}
    levels=[leaves]
    while len(levels[-1])>1:
        l=levels[-1]; nxt=[node(l[i],l[i+1]) for i in range(0,len(l)-1,2)]
        if len(l)%2: nxt.append(l[-1])
        levels.append(nxt)
    proofs={}
    for lf in leaves:
        idx=levels[0].index(lf); p=[]
        for l in levels[:-1]:
            sib=idx^1
            if sib<len(l): p.append(l[sib])
            idx//=2
        proofs[lf]=p
    return levels[-1][0],proofs
def verify(lf,proof,root):
    h=lf
    for s in proof: h=node(h,s)
    return h==root
def ent(i,mint=0,bal=None,rel=None):
    return {'receiver':H(f'receiver-{i}'.encode()),'mint':H(f'mint-{mint}'.encode()),
            'balance':bal if bal is not None else 1000*i+7,'released':rel if rel is not None else 500*i+3}
U=2**64-1
cases={
 'empty':[],
 'one':[ent(1)],
 'two':[ent(1),ent(2)],
 'three':[ent(1),ent(2),ent(3,mint=1)],
 'five':[ent(1),ent(1,mint=1),ent(2,bal=U,rel=0),ent(3,bal=0,rel=U),ent(4,bal=0,rel=0)],
 'seven':[ent(i,mint=i%2) for i in range(1,8)],
}
out={'encoding':'leaf=sha256(0x00||receiver||mint||balance_u64_le||released_u64_le); node=sha256(0x01||min||max); leaves sorted by hash; unpaired node promoted; empty root=sha256("")','cases':[]}
for name,es in cases.items():
    root,proofs=build(es)
    c={'name':name,'root':root.hex(),'entries':[]}
    for e in es:
        lf=leaf(e); assert verify(lf,proofs[lf],root)
        c['entries'].append({'receiver':e['receiver'].hex(),'mint':e['mint'].hex(),'balance':str(e['balance']),'released':str(e['released']),'leaf':lf.hex(),'proof':[p.hex() for p in proofs[lf]]})
    out['cases'].append(c)
# negative: inner node of 'three' presented as a leaf with remaining proof
r,pr=build(cases['three']); ls=sorted(leaf(e) for e in cases['three']); inner=node(ls[0],ls[1])
assert verify(inner,[ls[2]],r)  # inner node verifies as a raw hash...
out['inner_node_as_leaf']={'case':'three','inner_node':inner.hex(),'proof':[ls[2].hex()],'note':'verifies as a hash path, but no entry encodes to it: the 0x00/0x01 prefixes make leaf(e)==inner impossible without a sha256 collision'}
json.dump(out,open('/tmp/r8vec/balance-root-vectors.json','w'),indent=2)
print(H(b'').hex()); print([ (c['name'],c['root'][:16],[len(e['proof']) for e in c['entries']]) for c in out['cases']])
