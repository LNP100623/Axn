import json
import os
import sys
import time
import urllib.parse
import urllib.request

# 用 GitHub API 建 Release 并上传资产
# 用法：
#   python3 scripts/gh_release.py create <repo> <tag> <body_file>
#   python3 scripts/gh_release.py upload <repo> <tag> <file>

cmd = sys.argv[1]
repo = sys.argv[2]
token = os.environ.get('GH_TOKEN', '')
if not token:
    sys.stderr.write('缺少 GH_TOKEN\n')
    sys.exit(1)

API = 'https://api.github.com/repos/' + repo
HDR = {
    'Authorization': 'Bearer ' + token,
    'Accept': 'application/vnd.github+json',
}


def call(url, method='GET', data=None, extra=None, timeout=300):
    h = dict(HDR)
    if extra:
        h.update(extra)
    req = urllib.request.Request(url, data=data, method=method, headers=h)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        raw = resp.read()
        return json.loads(raw) if raw else {}


def find_release(tag):
    try:
        return call(API + '/releases/tags/' + urllib.parse.quote(tag))
    except Exception:
        return None


if cmd == 'create':
    tag = sys.argv[3]
    body_file = sys.argv[4]
    body = open(body_file, encoding='utf-8').read() if os.path.exists(body_file) else ''

    rel = find_release(tag)
    if rel:
        print('Release %s 已存在（id=%s）' % (tag, rel['id']))
        print(rel['id'])
        sys.exit(0)

    payload = json.dumps({
        'tag_name': tag,
        'name': 'Hyper Axn ' + tag,
        'body': body,
        'draft': False,
        'prerelease': False,
    }).encode('utf-8')

    rel = call(API + '/releases', method='POST', data=payload,
               extra={'Content-Type': 'application/json'})
    print('已创建 Release %s（id=%s）' % (tag, rel['id']))
    print(rel['id'])

elif cmd == 'upload':
    tag = sys.argv[3]
    path = sys.argv[4]
    name = os.path.basename(path)

    rel = find_release(tag)
    if not rel:
        sys.stderr.write('找不到 Release %s，先跑 create\n' % tag)
        sys.exit(1)
    rel_id = rel['id']

    with open(path, 'rb') as f:
        data = f.read()

    # 资产类型按扩展名判定：APK 用 Android 包类型，否则按 zip
    if name.lower().endswith('.apk'):
        ctype = 'application/vnd.android.package-archive'
    else:
        ctype = 'application/zip'

    # 先上传新文件再删旧同名资产：先删后传的话，上传一旦失败
    # 旧附件也没了，用户那头就是「下载链接 404」。
    # 同名已存在时先改成带时间戳的名字传，传成功再删旧的并改回原名。
    same = [a for a in call(API + '/releases/%s/assets' % rel_id)
            if a['name'] == name]
    upload_name = ('%s.tmp%d%s' % (os.path.splitext(name)[0],
                                   int(time.time()),
                                   os.path.splitext(name)[1])) if same else name

    url = ('https://uploads.github.com/repos/%s/releases/%s/assets?name=%s'
           % (repo, rel_id, urllib.parse.quote(upload_name)))
    h = dict(HDR)
    h['Content-Type'] = ctype
    req = urllib.request.Request(url, data=data, method='POST', headers=h)
    with urllib.request.urlopen(req, timeout=600) as resp:
        d = json.loads(resp.read())

    if same:
        new_id = d['id']
        for a in same:
            call(API + '/releases/assets/%s' % a['id'], method='DELETE')
            print('已删除同名旧资产 %s' % name)
        call(API + '/releases/assets/%s' % new_id, method='PATCH',
             data=json.dumps({'name': name}).encode('utf-8'),
             extra={'Content-Type': 'application/json'})
        d['name'] = name

    print('上传完成：%s（%d KB）' % (d['name'], d['size'] // 1024))
    print(d['browser_download_url'].replace(upload_name, name))

else:
    sys.stderr.write('未知命令 %s\n' % cmd)
    sys.exit(1)
