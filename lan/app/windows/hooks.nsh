; Lets players on the same network reach a hosted battle, so that Windows does not ask during the first one.
; Only this app is allowed, and only from the local network.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec 'taskkill /F /IM star-skirmishers-server.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Star Skirmishers - Private Server"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="Star Skirmishers - Private Server" dir=in action=allow program="$INSTDIR\star-skirmishers-private-server.exe" remoteip=localsubnet profile=any'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Star Skirmishers - Private Server"'
  Pop $0
!macroend
