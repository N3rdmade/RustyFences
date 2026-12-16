$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$name='rustyfiles-pick-'+[guid]::NewGuid().ToString('N')
$pipe=[IO.Pipes.NamedPipeServerStream]::new($name,[IO.Pipes.PipeDirection]::InOut,1,[IO.Pipes.PipeTransmissionMode]::Byte,[IO.Pipes.PipeOptions]::Asynchronous)
try {
    $wait=$pipe.BeginWaitForConnection($null,$null)
    $process=Start-Process -FilePath $env:RF_APP -ArgumentList @('--pick',('\'+'\.\pipe\'+$name)) -PassThru
    if(!$wait.AsyncWaitHandle.WaitOne(20000)){throw 'RustyFiles did not connect to the picker.'}
    $pipe.EndWaitForConnection($wait)
    $body=[Text.Encoding]::UTF8.GetBytes($env:RF_REQUEST)
    $pipe.Write([BitConverter]::GetBytes([int]$body.Length),0,4)
    $pipe.Write($body,0,$body.Length)
    $pipe.Flush()
    $reader=[IO.BinaryReader]::new($pipe)
    $n=$reader.ReadUInt32()
    if($n -gt 1048576){throw 'Invalid response size.'}
    $result=[Text.Encoding]::UTF8.GetString($reader.ReadBytes($n)) | ConvertFrom-Json
    if($result.windows){throw 'Windows picker disabled.'}
    if($result.ok){[Console]::Write([string]$result.paths[0])}
} finally {$pipe.Dispose()}
