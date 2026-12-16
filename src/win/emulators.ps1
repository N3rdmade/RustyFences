$ErrorActionPreference='Stop'
$shell=New-Object -ComObject WScript.Shell
foreach($row in ($env:RF_LINKS | ConvertFrom-Json)){
    $shortcut=$shell.CreateShortcut($row.link)
    $shortcut.TargetPath=$row.target
    $shortcut.Arguments=''
    $shortcut.WorkingDirectory=if($row.folder){$row.target}else{[IO.Path]::GetDirectoryName($row.target)}
    $shortcut.IconLocation=$row.art+',0'
    $shortcut.Save()
}
