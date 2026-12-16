$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
function Ask($message) {
    [System.Windows.Forms.MessageBox]::Show($message,"RustyFences $env:RUSTY_CURRENT",'YesNo','Question') -eq 'Yes'
}
function Notice($message) {
    [void][System.Windows.Forms.MessageBox]::Show($message,'RustyFences updates')
}
$repo='N3rdmade/RustyFences'
$gh=Join-Path $env:ProgramFiles 'GitHub CLI\gh.exe'
$env:GH_PROMPT_DISABLED='1'
$env:GH_HOST='github.com'
function ReadGit($path) {
    $json = & $gh api --hostname github.com "repos/$repo/$path" 2>$null
    if($LASTEXITCODE -ne 0){throw 'GitHub request failed.'}
    ($json -join "`n") | ConvertFrom-Json
}
try {
    if(!(Test-Path -LiteralPath $gh)){throw 'GitHub CLI is not installed.'}
    $meta=ReadGit 'contents/latest.json?ref=main'
    $info=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($meta.content)) | ConvertFrom-Json
    if($info.version -notmatch '^\d+\.\d+\.\d+$' -or $info.sha256 -notmatch '^[a-f0-9]{64}$'){throw 'Invalid manifest'}
    if([version]$info.version -le [version]$env:RUSTY_CURRENT){Notice "RustyFences $env:RUSTY_CURRENT is up to date.";exit}
    if(!(Ask "RustyFences $($info.version) is available. Download the installer and check its SHA-256 checksum?")){exit}
    $file=ReadGit 'contents/downloads/RustyFences-Setup.exe?ref=main'
    if($file.sha -notmatch '^[a-f0-9]{40}$' -or $file.size -gt 50000000){throw 'Unexpected installer metadata'}
    $blob=ReadGit "git/blobs/$($file.sha)"
    $bytes=[Convert]::FromBase64String($blob.content)
    $sum=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($bytes)).Replace('-','')
    if($sum -ne $info.sha256){Notice 'Installer checksum mismatch. Nothing was installed.';exit 1}
    $dir=New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
    $out=Join-Path $dir.FullName 'RustyFences-Setup.exe'
    [IO.File]::WriteAllBytes($out,$bytes)
    if(Ask 'Checksum verified. Exit RustyFences from the fence menu, then click Yes to run the installer.'){
      if((Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash -ne $info.sha256){throw 'File changed'}
      Start-Process -FilePath $out
    }else{Start-Process explorer.exe -ArgumentList ('"'+$dir.FullName+'"')}
} catch {
    if(Ask "The private repository requires GitHub access. Open the download page in your browser? Sign in with an account that can access $repo. For in-app checks, install GitHub CLI and sign in."){
        Start-Process 'https://github.com/N3rdmade/RustyFences#updates'
    }
}
