# 総合検証レポート（2026-11-10T18:47:12+09:00）

## 1. 指示・運用

```text
patches  : result: ready=1 applied=10 conflict=0
health   : SUMMARY: warn=1 fail=0
selftest : == RESULT: PASS ==
verify   : 2026-11-10T18:43:49+09:00 == PASS auto-20261110-040041
drift    : == RESULT: OK ==
apt      : 0 pending
```

## 2. 健康WARN

```text
disk pending sectors                       WARN (smartd alerts=48 (check /dev/sda))
```

## 3. リソース

```text
/dev/nvme0n1p7  587G  424G  133G  77% /
/dev/sdb1       440G  126G  309G  29% /mnt/timeshift
Archived and active journals take up 1021.1M in the file system.
```
