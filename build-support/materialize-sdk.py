#!/usr/bin/env python3
"""Install verified SDK artifacts into a content-addressed local build context."""
import argparse
import json
import os
from pathlib import Path
import sys
from sdk_storage import previous_tree, share_file

root=Path(os.environ['MDP_CONTEXT']).resolve()
sys.path.insert(0,str(root/'tools/mdp/src'))
from mdp.cli import assemble,atomic_json,digest,verified_layout

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('kind',choices=['native','shared'])
args=parser.parse_args()
receipts=json.loads((root/'.mdp/builds.json').read_text())
names=['runtime','fonts'] if args.kind=='native' else ['runtime','fonts','viewkit','devkit-host','shared-sdk','system-components']
artifacts=[{'path':receipts[name]['artifact'],'sha256':receipts[name]['sha256'],'package':receipts[name]['package']} for name in names]
configuration={'format':1,'target':'x86_64-mochios','abi':'mochios-1','artifacts':artifacts}
directory=root/'.mdp'/('sdk-'+args.kind)
directory.mkdir(parents=True,exist_ok=True)
mirrors=[]
for artifact in artifacts:
    source=root/artifact['path'];target=directory/(artifact['package']['name']+'.tar.mdp')
    if not source.is_file() or source.is_symlink():
        raise ValueError(f'Invalid SDK artifact: {source}')
    if target.is_symlink() or not target.is_file() or not source.samefile(target):
        target.unlink(missing_ok=True)
        try:os.link(source,target)
        except OSError:__import__('shutil').copyfile(source,target)
    mirrors.append(dict(artifact,path=target.name))
configuration['artifacts']=mirrors
lock=directory/'assembly.lock';atomic_json(lock,configuration)
areas={'sdk','system'} if args.kind=='native' else {'sdk-shared','system','host-tools'}
identity,layout=verified_layout(lock,areas)
output=root/'out/sdk/contexts'/identity
bindings=root/('out/cache/mdp/'+args.kind+'-bindings.json')
previous=None
if not output.exists():
    previous=previous_tree(bindings,output.parent,args.kind)
    assemble(lock,output,areas)

# A cache hit still has to match every installed file, alias and mode. Extra
# headers or libraries would change the compiler's search results as well.
tree=output/'tree'
if output.is_symlink() or tree.is_symlink() or not tree.is_dir():
    raise ValueError('Invalid SDK context directory')
remaining=set(layout)
for path in tree.rglob('*'):
    if not path.is_symlink() and path.is_dir():
        continue
    name=path.relative_to(tree).as_posix()
    expected=layout.get(name)
    if not expected:
        raise ValueError(f'Unexpected SDK entry: {name}')
    remaining.remove(name)
    if 'target' in expected:
        if not path.is_symlink() or os.readlink(path)!=expected['target']:
            raise ValueError(f'SDK alias changed: {name}')
        continue
    if path.is_symlink() or not path.is_file() or digest(path)!=expected['sha256']:
        raise ValueError(f'SDK file changed: {name}')
    mode=expected['mode'] & 0o555
    if path.stat().st_mode & 0o7777 != mode:
        if path.stat().st_nlink != 1:
            raise ValueError(f'Shared SDK file mode changed: {name}')
        path.chmod(mode)
    if previous and mode==0o444:
        share_file(tree,previous,name,expected['sha256'])
if remaining:
    raise ValueError(f'Missing SDK file: {min(remaining)}')
if args.kind=='native':
    values={'RUST_SDK':str(output/'tree/sdk/native'),'FONT_ASSETS':str(output/'tree/system/libraries/fonts')}
else:
    prefix=output/'link-prefix/usr/lib'
    if prefix.resolve()!=prefix:
        raise ValueError('SDK library prefix must not be redirected')
    prefix.mkdir(parents=True,exist_ok=True)
    links={}
    for file in sorted((tree/'system/libraries').rglob('*')):
        if file.is_file() and '.so' in file.name:
            if links.setdefault(file.name,file.resolve())!=file.resolve():
                raise ValueError(f'Ambiguous SDK library: {file.name}')
    for name,target in list(links.items()):
        if '.so.' in name:
            short=name.split('.so.',1)[0]+'.so'
            if short not in links:
                links[short]=Path(name)
            elif not links[short].is_absolute() and links[links[short].name]!=target:
                raise ValueError(f'Ambiguous SDK library alias: {short}')
    if any(path.name not in links for path in prefix.iterdir()):
        raise ValueError('Unexpected SDK library in link prefix')
    for name,target in links.items():
        path=prefix/name
        if not os.path.lexists(path):
            path.symlink_to(target)
        elif not path.is_symlink() or path.readlink()!=target:
            raise ValueError(f'SDK library link changed: {name}')
    values={'SHARED_SDK':str(output/'tree/sdk-shared/sdk'),'WEBKIT_PREFIX':str(output/'link-prefix'),'MSIGN':str(output/'tree/host-tools/msign'),'MPACK':str(output/'tree/host-tools/mpack')}
atomic_json(bindings,values)
