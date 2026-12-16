$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
function Query($class){ Get-CimInstance -ClassName $class -ErrorAction SilentlyContinue }
function Metric($key,$name,$value,$detail){
    [ordered]@{key=$key;name=[string]$name;value=$value;detail=$detail}
}
$cpu=Query Win32_Processor | Select-Object -First 1
$gpu=@(Query Win32_VideoController | ForEach-Object {$_.Name}) -join ' / '
$count=0
while ($null -ne [Console]::ReadLine()){
 try{
    $rows=@()
    $proc=Query Win32_PerfFormattedData_Counters_ProcessorInformation | Where-Object Name -eq '_Total' | Select-Object -First 1
    $mhz=$proc.ProcessorFrequency
    if (!$mhz){$mhz=$cpu.CurrentClockSpeed}
    $clock=if($mhz){'{0:N2} GHz' -f ($mhz/1000)}else{'Clock unavailable'}
    $rows+=Metric 'CPU' $cpu.Name $proc.PercentProcessorTime $clock
    $engines=@(Query Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | Where-Object {$_.Name -match 'engtype_3D' } | Group-Object {$_.Name -replace '^pid_\d+_',''})
    $busy=$null
    foreach($e in $engines){$sum=($e.Group|Measure-Object UtilizationPercentage -Sum).Sum;if($null -eq $busy -or $sum -gt $busy){$busy=$sum}}
    $rows+=Metric 'GPU' $gpu $busy 'Busiest 3D engine'
    $os=Query Win32_OperatingSystem
    $total=$os.TotalVisibleMemorySize
    if($total){
        $used=$total-$os.FreePhysicalMemory
        $rows+=Metric 'RAM' ('{0:N1} of {1:N1} GB' -f ($used/1MB),($total/1MB)) (100*$used/$total) 'Physical memory'
    }else{$rows+=Metric 'RAM' 'Unavailable' $null ''}
    if($count%10 -eq 0){$volumes=@(Query Win32_LogicalDisk|Where-Object {$_.DriveType -eq 3 -and $_.Size})}
    $count++
    $drives=@(Query Win32_PerfFormattedData_PerfDisk_LogicalDisk)
    foreach($v in $volumes){
        $d=$drives|Where-Object Name -eq $v.DeviceID|Select-Object -First 1
        $activity=if($null -ne $d.PercentIdleTime){100-[double]$d.PercentIdleTime}else{$null}
        $rate=if($d){'{0:N1} MB/s' -f ($d.DiskBytesPersec/1MB)}else{'Unavailable'}
        $rows+=Metric $v.DeviceID ('{0}   {1:N0} / {2:N0} GB free' -f $v.VolumeName,($v.FreeSpace/1GB),($v.Size/1GB)) $activity $rate
    }
    [Console]::WriteLine((ConvertTo-Json -InputObject @{rows=$rows} -Compress -Depth 4))
 }catch{[Console]::WriteLine('{}')}
}
