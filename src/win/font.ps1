$ErrorActionPreference='Stop'
[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
$client=New-Object System.Net.WebClient
$bytes=$client.DownloadData($env:RF_FONT_URL)
if ($bytes.Length -ne [int]$env:RF_FONT_SIZE){throw 'Size mismatch'}
$prefix=[Text.Encoding]::ASCII.GetBytes('blob '+$bytes.Length+[char]0)
$sha=[Security.Cryptography.SHA1]::Create()
$hash=[BitConverter]::ToString($sha.ComputeHash([byte[]]($prefix+$bytes))).Replace('-','')
if ($hash -ne $env:RF_FONT_ID){throw 'Wrong font revision'}
[IO.File]::WriteAllBytes($env:RF_FONT_FILE,$bytes)
