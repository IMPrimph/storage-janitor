!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "StorageJanitorMemory"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "StorageJanitorDisk"
!macroend
