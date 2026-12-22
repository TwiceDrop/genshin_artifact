@echo off
setlocal DisableDelayedExpansion
set "GG_CHECK_FILE=%~f0"
echo GGScanner network check - please wait...
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -Command "$s=[IO.File]::ReadAllText($env:GG_CHECK_FILE,[Text.Encoding]::UTF8); & ([scriptblock]::Create($s.Substring($s.LastIndexOf('#PS-BEGIN')+9)))"
if errorlevel 1 echo Check failed. Please report the error code without personal information.
pause
exit /b
#PS-BEGIN
$ErrorActionPreference = 'Stop'
$dir = [IO.Path]::GetDirectoryName($env:GG_CHECK_FILE)
$url = [uri]'https://ggartifact.com/good/genshin_scanner_data.json'
$lines = New-Object 'System.Collections.Generic.List[string]'
function Report([string]$line) {
    $lines.Add($line)
    Write-Host $line
}
function Test-Catalog($data) {
    $c = $data.capture
    if ($data.formatVersion -ne 1 -or !$data.sourceRevision -or $data.sourceRevision -cne $c.git_hash -or $c.version -ne 1 -or !$data.mappings) { return $false }
    foreach ($key in 'artifact_map','character_map','weapon_map','set_map','affix_map','property_map','skill_type_map') {
        if (!$c.$key -or @($c.$key.psobject.Properties).Count -lt 1) { return $false }
    }
    return (@($c.artifact_map.psobject.Properties).Count -ge 100)
}
function Check-Download([bool]$direct) {
    $mode = if ($direct) { '直连' } else { 'Windows 默认连接' }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $response = $null
    $request = [Net.HttpWebRequest]::Create($url)
    if ($direct) { $request.Proxy = $null }
    $request.Timeout = 15000
    $request.ReadWriteTimeout = 10000
    $request.AllowAutoRedirect = $false
    $request.CachePolicy = New-Object System.Net.Cache.RequestCachePolicy('NoCacheNoStore')
    $stage = '请求'
    try {
        $response = $request.GetResponse()
        $code = [int]$response.StatusCode
        if ($code -ne 200) { return "HTTP $code" }
        $stage = '下载'
        $stream = $response.GetResponseStream()
        $buf = New-Object byte[] 16384
        $memory = New-Object IO.MemoryStream
        while (($n = $stream.Read($buf,0,$buf.Length)) -gt 0) {
            if ($watch.Elapsed.TotalSeconds -gt 30) { return '下载超时' }
            if ($memory.Length + $n -gt 8MB) { return '超过 8 MiB' }
            $memory.Write($buf,0,$n)
        }
        $stage = 'JSON 解析'
        $data = ConvertFrom-Json -InputObject ([Text.Encoding]::UTF8.GetString($memory.ToArray()))
        if (!(Test-Catalog $data)) { return 'HTTP 200，数据结构不符' }
        return '通过'
    } catch [Net.WebException] {
        $e = $_.Exception
        if ($e.Response) {
            $status = [int]$e.Response.StatusCode
            $e.Response.Close()
            return "HTTP $status"
        }
        return "$stage $($e.Status)"
    } catch {
        return "$stage 失败 ($($_.Exception.GetType().Name))"
    } finally {
        if ($response) { $response.Close() }
        Report "$mode 耗时 $($watch.ElapsedMilliseconds) ms"
    }
}
Report "GGScanner 原神数据下载排障  $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')"
Report "目标 $url"
Report '只检测公开数据下载和缓存结构，不抓包，不上传报告。'
try {
    $dns = [Net.Dns]::GetHostAddresses($url.Host)
    Report "DNS 解析成功，IPv4 数量 $(@($dns | Where-Object AddressFamily -eq InterNetwork).Count)，IPv6 数量 $(@($dns | Where-Object AddressFamily -eq InterNetworkV6).Count)"
} catch { Report 'DNS 解析失败' }
$tcp = New-Object Net.Sockets.TcpClient
try {
    $task = $tcp.ConnectAsync($url.Host,443)
    if ($task.Wait(10000)) { Report 'TCP 443 直连成功' } else { Report 'TCP 443 直连超时' }
} catch { Report "TCP 443 直连失败 ($($_.Exception.GetBaseException().GetType().Name))" }
finally { $tcp.Dispose() }
$proxyVars = [bool]($env:HTTPS_PROXY -or $env:ALL_PROXY -or $env:HTTP_PROXY)
Report "存在代理环境变量 $proxyVars"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$normal = Check-Download $false
Report "Windows 默认连接（TLS 1.2） $normal"
$direct = Check-Download $true
Report "直连（TLS 1.2） $direct"
$cache = Join-Path $dir 'data\genshin_scanner_data.json'
if (![IO.File]::Exists((Join-Path $dir 'GGScanner.exe'))) {
    Report '未在同目录发现 GGScanner.exe，跳过缓存检查。'
} elseif (![IO.File]::Exists($cache)) {
    Report '同目录 data 下未找到缓存或无法访问。'
} else {
    try {
        if ((Get-Item -LiteralPath $cache).Length -gt 9MB) { Report '缓存过大，跳过读取。' }
        else {
            $disk = ConvertFrom-Json -InputObject ([IO.File]::ReadAllText($cache))
            $age = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - [long]$disk.fetchedAt
            if (!(Test-Catalog $disk.data)) { Report '缓存结构不符，可能与版本有关。' }
            elseif ($disk.fetchedAt -le 0 -or $age -lt 0) { Report '缓存时间异常，请核对系统时间。' }
            elseif ($age -ge 7200) { Report '缓存结构初检通过，已满两小时，启动时会尝试更新。' }
            else { Report '缓存结构初检通过，未满两小时。' }
        }
    } catch { Report "缓存读取或解析失败 ($($_.Exception.GetType().Name))" }
}
if ($normal -eq '通过' -and $direct -eq '通过') {
    Report '两种方式均能下载。请在 GGScanner 点“刷新数据”，若仍失败，附上脱敏后的完整错误。'
} elseif ($normal -eq '通过' -or $direct -eq '通过') {
    Report '两种连接结果不同。请核对系统代理和应用联网权限，换手机热点再测一次。'
} elseif ("$normal $direct" -match 'TrustFailure|SecureChannelFailure') {
    Report '安全连接失败。请核对系统日期和时间，换手机热点复测，保留证书校验。'
} else {
    Report '两种方式均未通过。请用浏览器试开上方地址，换手机热点再运行脚本，对比两份报告。'
}
Report '此检查使用 Windows PowerShell，结果仅代表当前连接，不验证游戏登录或背包解析。'
$name = 'GGScanner-Report-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '.txt'
try {
    [IO.File]::WriteAllLines((Join-Path $dir $name),$lines.ToArray(),[Text.Encoding]::UTF8)
    Write-Host "请发回脚本旁的 $name"
} catch { Write-Host '报告无法写入，请截图发回上面的检测结果。' }
