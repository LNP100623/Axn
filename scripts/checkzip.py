import zipfile
import sys

z = zipfile.ZipFile(sys.argv[1])
bad = []
for info in z.infolist():
    mode = info.external_attr >> 16
    perm = mode & 0o777
    flag = ''
    if info.filename in ('lockd', 'META-INF/com/google/android/update-binary',
                         'customize.sh', 'action.sh', 'service.sh', 'uninstall.sh'):
        if not (perm & 0o100):
            bad.append(info.filename)
        flag = ' [需可执行]'
    print('%-45s %04o%s' % (info.filename, perm, flag))

print()
if bad:
    print('错误：以下文件缺少执行位：', bad)
    sys.exit(1)
print('权限位检查通过')
