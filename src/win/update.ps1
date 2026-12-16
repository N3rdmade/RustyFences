$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$repo='N3rdmade/RustyFences'
$env:GH_PROMPT_DISABLED='1'
$env:GH_HOST='github.com'
$gh=@(
    (Join-Path $env:ProgramFiles 'GitHub CLI\gh.exe')
    (Join-Path $env:LOCALAPPDATA 'Programs\GitHub CLI\gh.exe')
    (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links\gh.exe')
    (Get-Command gh.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source)
) | Where-Object {$_ -and [IO.File]::Exists($_)} | Select-Object -First 1
function ReadGit($path) {
    if($path.StartsWith('git/blobs/')){
        $encoded = & $gh api --hostname github.com ('repos/'+$repo+'/'+$path) --jq '.content' 2>$null
        if($LASTEXITCODE -ne 0){throw 'Installer download failed.'}
        return @{content=($encoded -join '')}
    }
    $json = & $gh api --hostname github.com ('repos/'+$repo+'/'+$path) 2>$null
    if($LASTEXITCODE -ne 0){throw 'GitHub request failed.'}
    ($json -join "`n") | ConvertFrom-Json
}
if(!$gh){'Install GitHub CLI or open the private download page in your browser.';exit}
if($env:RF_ACTION -eq 'login'){
    Remove-Item Env:GH_PROMPT_DISABLED -ErrorAction SilentlyContinue
    Start-Process -FilePath $gh -ArgumentList 'auth login --hostname github.com --git-protocol https --web'
    'Finish signing in in the GitHub window, then check again.'
    exit
}
try {
    $meta=ReadGit 'contents/latest.json?ref=main'
    $info=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($meta.content)) | ConvertFrom-Json
} catch {
    'Check your connection and sign in with access to N3rdmade/RustyFences.'
    exit
}
if($info.version -notmatch '^\d+\.\d+\.\d+$' -or $info.sha256 -notmatch '^[a-f0-9]{64}$'){'Invalid GitHub update manifest.';exit}
if([version]$info.version -le [version]$env:RUSTY_CURRENT){'Up to date. Installed version '+$env:RUSTY_CURRENT;exit}
if($env:RF_ACTION -ne 'download'){'Available: '+$info.version;exit}
try {
    $file=ReadGit 'contents/downloads/RustyFences-Setup.exe?ref=main'
    if($file.sha -notmatch '^[a-f0-9]{40}$' -or $file.size -gt 50000000){throw 'Unexpected installer metadata'}
    $blob=ReadGit ('git/blobs/'+$file.sha)
    $bytes=[Convert]::FromBase64String($blob.content)
    $sum=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($bytes)).Replace('-','')
    if($sum -ne $info.sha256){'Installer checksum mismatch. Download discarded.';exit}
    $dir=New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
    $out=Join-Path $dir.FullName 'RustyFences-Setup.exe'
    [IO.File]::WriteAllBytes($out,$bytes)
    if((Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash -ne $info.sha256){throw 'File changed'}
    Add-Type -AssemblyName System.Windows.Forms
    $ask=[System.Windows.Forms.MessageBox]::Show(('Version '+$info.version+' verified. Close RustyFences and run the unsigned installer?'),'RustyFences update','YesNo','Question')
    if($ask -ne 'Yes') {Remove-Item -LiteralPath $out; 'Installation cancelled.';exit}
    $app=Get-Process -Id ([int]$env:RF_PID) -ErrorAction SilentlyContinue
    if($app){
        'RESTART'
        [Console]::Out.Flush()
        if(!$app.WaitForExit(60000)){throw 'Close RustyFences first'}
    }
    if((Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash -ne $info.sha256){throw 'File changed'}
    Start-Process -FilePath $out
} catch {
    'Download failed. Try again or open the GitHub download page.'
}
