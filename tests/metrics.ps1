function Get-CimInstance($ClassName){
 switch ($ClassName){
  'Win32_Processor' {[pscustomobject]@{Name='Test CPU';CurrentClockSpeed=4100}}
  'Win32_PhysicalMemory' {
   [pscustomobject]@{Manufacturer='Example';PartNumber=' DIMM-16 ';ConfiguredClockSpeed=3200;Speed=3600}
   [pscustomobject]@{Manufacturer='Example';PartNumber='DIMM-16';ConfiguredClockSpeed=0;Speed=3200}
  }
  'Win32_VideoController' {[pscustomobject]@{Name='Test GPU'}}
  'Win32_PerfFormattedData_Counters_ProcessorInformation' {[pscustomobject]@{Name='_Total';PercentProcessorTime=24;ProcessorFrequency=4000}}
  'Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine' {
   [pscustomobject]@{Name='pid_1_gpu0_engtype_3D';UtilizationPercentage=12}
   [pscustomobject]@{Name='pid_2_gpu0_engtype_3D';UtilizationPercentage=19}
   [pscustomobject]@{Name='pid_1_gpu1_engtype_3D';UtilizationPercentage=11}
  }
  'Win32_OperatingSystem' {[pscustomobject]@{TotalVisibleMemorySize=16MB;FreePhysicalMemory=4MB}}
  'Win32_LogicalDisk' {[pscustomobject]@{DriveType=3;DeviceID='C:';Size=500GB;FreeSpace=200GB}}
  'Win32_PerfFormattedData_PerfDisk_LogicalDisk' {[pscustomobject]@{Name='C:';PercentIdleTime=68;DiskBytesPersec=8MB}}
 }
}
. "$PSScriptRoot/../src/win/monitor.ps1"
