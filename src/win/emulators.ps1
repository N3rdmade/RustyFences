$ErrorActionPreference='Stop'
$shell=New-Object -ComObject WScript.Shell
foreach($row in ($env:RF_LINKS | ConvertFrom-Json)){
    $shortcut=$shell.CreateShortcut($row.link)
    $shortcut.TargetPath=$row.exe
    $shortcut.Arguments=''
    $shortcut.WorkingDirectory=[IO.Path]::GetDirectoryName($row.exe)
    $shortcut.IconLocation=$row.art+',0'
    $shortcut.Save()
}
