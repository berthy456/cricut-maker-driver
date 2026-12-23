# Design Space bridge protocol

Read out of `Contents/Resources/app.asar` (Design Space 9.79.83) and
`Contents/Resources/plugins/device-common/CricutDevice` (universal binary, 11 086 656 B).
Nothing here was captured from the wire; it is the vendor's own naming.

Two layers:

| layer | carrier | this repo |
|---|---|---|
| app → bridge | protobuf, namespace `NativeModel.Bridge`, 138 messages | names only |
| bridge → machine | opcode frames over RFCOMM/BLE | `src/opcode.rs`, `src/frame.rs` |

## Envelope: `PBCommonBridge`

One message carries every bridge request and response. Field numbers are protobuf tags.

```
   6 status            64 machineStatus      103 matcutExecutionPlan
   2 handle            11 dialPosition       111 materialSelectedPayload
   3 interaction       29 bluetoothReadSize  65 toolDetectedV2
 119 reportedBridgeError 30 bluetoothReadData 66 detectingPathType
   7 bridgeError       77 requiredFirmwareVersion 68 toolExpectedV2
   8 exception         17 authData           34 forceBtUpdate
  26 message            9 device             33 selectedOption
  55 messageProgress   79 deviceAnalyticMachineSummary 35 webRequest
  53 success           87 base64DevicesHelloKeyResponse 71 firmwareFile
  25 result            88 base64DevicesKeyResponse 78 firmwareUpdateConfig
  37 interfaceField    89 devicesHelloRequest 38 cartridgeData
  39 firmwareVersion   90 devicesResponseRequest 41 analyticMachineId
  40 pluginVersion      5 matId             42 entitleResult
  69 logId             14 toolInfo          106 cartridgeImageSetGroupJson
  75 processId         15 abortCut          107 cartridgeImageSetGroupEncrypted
 116 bluetoothNameToMachineType 16 progress  43 offset
  60 methodAction      18 restart           44 fiducial
  86 lastKnownRssi     22 matPathData       45 testCutPath
  98 command           32 accessory         46 testCutResult
 117 readEdgeSensor   127 accessoryV2       47 calibrationCutPath
 115 cdtTestPatterns  131 customerTheta     48 calibrationCutResult
 112 forceCurve        96 drawVectors       49 confirmationCutPath
 101 recordingRepo     72 speedSettingsZts  50 confirmationCutResult
 102 unitDevicesState  73 toolSettingsZts   51 commit
 100 backlashExecution 67 reprogramDevice   52 offsets
 108 athenaHomeThetaResult 109 thisComputerMacAddress 128 cutSquaresToAdjustPressure
 113 gearRatio        110 thisComputerBluetoothVersion 129 matLoadDeviceState
 118 penToBlade        56 matPathError      133 driverRollerCleaningConfig
 121 thetaBias         58 name              134 ptcTestsData
  81 forceAccessoryType 59 notification     135 btAutoPairConfig
  83 matType           97 machineDefaultStates 136 connectionDiagnosticInfo
  84 forceGaugeSettings 99 machineMode      137 logLevel
  91 forceGaugeHistoryItem                 138 connectionSelfHealInfo
  93 forceGaugeHistories                   139 cprAvailable
 120 bluetoothTimeout                      140 cprEngage
 122 thetaHomeOffset                       141 cprResult
 123 devicePathPayload                     124 autoTuneSensorType
 125 prodLineParallelOffset                126 rawCustomCommand
```

`126 rawCustomCommand` is `PBRawCommandRequestResponse`:

```
requestCommand (int)  responseCommand (int)  responseTotalSize (int)  timeout (int)
requestCommandBytes (bytes)  responseCommandBytes (bytes)
```

The vendor's own escape hatch: an opcode number plus raw payload bytes.

## Wire-facing messages

| message | fields |
|---|---|
| `PBAck` | `ackReceived` `commandDropped` `motorError` `statusByte1` `statusByte2` `errorCode` `fifoCount` `pausePressed` `matloadUnloadPressed` `bytesReceived` `bridgeErrorEnum` `bridgeErrorSeverity` |
| `PBSetMachineState` | `head` `pressureTable` `pressureSelect` `materialLength` `materialWidth` `maxSpeed` `penMotorSpeed` `bladeMotorSpeed` `cutBezier` `tangentialTheta` `doOverride` `encoderCounts` `ack` |
| `PBDrawVectors` | `vectors[]` `inBladeAngle` `outBladeAngle` `machineBladeAngle` `isClosedPath` |
| `PBDrawVector` | `cutType` `point` `completed` `attemptingToSend` `commandNumber` |
| `PBMachineInterface` | `led` `button` `commandsInBuffer` `dialPosition` `headState` |
| `PBMachineInterfaceState` | `power` `mat` `go` `pause` |
| `PBMachineStatus` | `bridgeError` `serial` `programmingInProgress` `bootloaderVariableStorageCorrupt` `userRomCrcInvalid` `crcMismatch` `rollbackFailure` `hardwarePlatformFailure` `tries` `bridgeErrorEnum` `bridgeErrorSeverity` |
| `PBGetFullStatus` | `lastZaXySpeed` `lastZbXySpeed` `lastZaEncoderOrHalfStep` `lastZbEncoderOrHalfStep` `lastZaPosMm` `lastZbPosMm` `lastRoughGramsA` `lastRoughGramsB` `serial` `firmwareVersion` `gearRatioA` `gearRatioB` |
| `PBToolSetting` | `tool` `pBiasEnabled` `rocThresholdEnabled` `tBiasEnabled` `useCalcOffsets` `centeredBl` `tanTheta` `parallelOffset` `laggingOffset` `liftThreshold` `node_1..node_5` |
| `PBToolInfo` | `tool` `line` `toolFromApi` `pathToPointsAlgorithm` `customOffset` `useCustomOffset` |
| `PBAccessory` | `color` `detectedTypeV2` `expectedTypeV2` `detectingPathType` `distinguishingFeature` |
| `PBMatCutExecutionPlan` | `id` `toolInfo` `matPathData` `sortingDistances` `groupedExecutions[]` |
| `PBMatPathData` | `imageData[]` `materialSize` `fiducialData[]` `pathEncrypted` `contourActiveFlags[]` `imageId` `imageName` `imageType` `importType` `fiducialId` `pathData` `pathColor` `distinguishingFeature` `pathId` `actualPathType` `transform` `artTool` `scanOffsetApplied` `totalV3` `totalThisPassV3` `totalNumPasses` `sentV3` `sentThisPassV3` `currentPassV2` `pathWidthPt` `pathHeightPt` `pathLengthPt` `pathAreaPt` `pathXLengthPt` `pathYLengthPt` `pathSplitData[]` `useCustomPressure` `customPressure` `inPoint` `outPoint` `boundingBox` `quadrant` `lastCutPathIndex` |
| `PBCommandLog` | `timestamp` `isRequest` `isEncrypted` `size` `hexBytes` `details` `timestampStr` `rawBytes` `commandTypeNew` |

`PBMatPathData.pathData` is a string, `pathEncrypted` says whether it is ciphered, and
`PBCommandLog.hexBytes` / `rawBytes` are the bridge's own hex dump of a wire frame.

## Enums

```
PBDeviceButton            DB_NONE 0   DB_PAUSE 1   DB_GO 2   DB_MAT 4   DB_POWER 8
PBDeviceLEDState          DLEDS_OFF 0  DLEDS_ON 1  DLEDS_FLASH 2  DLEDS_CURRENT 255
PBDrawVectorType          DVT_LINE_TO 0   DVT_CURVE_TO 1  DVT_MOVE_TO 2   DVT_LINE_IN 3
                          DVT_LINE_OUT 4  DVT_CURVE_IN 5  DVT_CURVE_OUT 6  DVT_CHECK_SUM 7
                          DVT_NONE 8      DVT_END_PATH 9
PBMatMode                 MAT_MODE_NORMAL_MAT 0  MAT_MODE_MAT_LESS 1  MAT_MODE_CARD_MAT 2
PBScanType                ST_FIDUCIAL_SENSOR 0   ST_MAT_SENSOR 1
PBMatloadOptions          MLO_ONLY_MATALIGN 0    MLO_ONLY_DETECT 1  MLO_BOTH 2
PBVectorToMachineSorting  VTMS_DEFAULT 0  VTMS_NONE 1  VTMS_Y_THEN_X_ASC 2  VTMS_Y_THEN_X_DSC 3
                          VTMS_X_THEN_Y_ASC 4  VTMS_X_THEN_Y_DSC 5  VTMS_KEEP_ARTIST_ORDER 6
                          VTMS_CSI_Y_INCREASING 7  VTMS_CSI_Y_DECREASING 8
                          VTMS_PARTITIONED_NEAREST_NEIGHBOR 9  VTMS_RECURSIVE_MST_TSP 10
PBMethodAction            NONE_MA 0  GET_PLUGIN_VERSION_MA 9  GET_OPEN_DEVICE_MA 10
                          GET_DRAW_VECTORS_MA 22  GET_PATH_FROM_VECTORS_MA 23
                          GET_MACHINE_DEFAULT_STATES_MA 24  GET_LEARNING_MODEL_MA 26
                          GET_MACHINE_MODES_MA 30  GET_COMMAND_LOG_MA 31
                          DRAW_BLT 2  DRAW_DEVICE_CUT_PATH_MA 32
                          ENABLE_BRIDGE_LOG_FILES 34  DISABLE_MATCUT_GRACEFUL_CLEANUP 17
                          DISABLE_PATH_IMPLICIT_MOVETO_FIX 33  UDS_DISABLE 0 UDS_ENABLE 1
                          UDS_RECORD 2  UDS_ENABLE_ONLY_UNIT_DEVICES 3
```

`PBDeviceButton` values do not match the button bits seen on the wire
(`src/opcode.rs`: `BUTTON_GO 0x02`, `BUTTON_LOAD 0x04`, `BUTTON_PAUSE 0x10`).
`DB_GO`/`DB_MAT` agree, `DB_PAUSE 1` does not. Unresolved.

## Interaction codes (`PBInteractionStatus`)

309 named codes. The groups a cut job walks through:

```
  0 riError              110 riWaitOnMatLoad        115 riWaitOnGo
  1 riComplete           111 riMatLoaded            116 riWaitOnGoOrPause
  2 riStartSuccess       112 riMatUnloaded          117 riGoPressed
  3 riCloseInteraction   113 riWaitOnMatUnload      118 riPausePressed
  4 riPing               114 riDialChanged          122 riDevicePaused
  5 riPingReply          125 riCartridgeChanged     123 riDeviceResumed
  6 riCloseInteractionSuccess 126 riDeviceDataUpdated 142 riExecuteCommand
  7 riLogMessage         135 riSendToolArray        143 riMatInMotion
  8 riGetLogLevel        136 riToolInfoReceived     146 riFlushCutDrawCommandDroppedNotice
  9 riSetLogLevel        137 riDetectingTool        147 riCommandFailedNotice
101 riNoDeviceConnected 138 riGetUnitDeviceState    148 riSendLEDAnimationToMachine
102 riMultipleDevicesConnected 139 riSetUnitDeviceState 155 riSetCommandTimeout1x
103 riSingleDeviceConnected 140 riGetRecording      156 riSetCommandTimeout2x
104 riOpeningDevice      141 riSetRecording         157 riSetCommandTimeout4x
105 riDeviceOpenSuccess  172 riSetFeatureFlags      158 riWaitForEndMoveProgress
106 riDeviceOpenFail     173 riSelfHeal             175 riConnectionSelfHealSuccess
107 riDeviceCloseSuccess 174 riToolInfoReceivedInvalidPressures 176 riConnectionSelfHealFailure
108 riDeviceCloseFail    153 riInteractionClosedDueToStartingNewInteraction
109 riSelectDevice       154 riMachineReportingNonSuccessNotification

700 riMATCUT                          720 riMATCUTSimulateCricutButtonPressed
701 riMATCUTNeedPathData              721 riMATCUTSimulatePauseButtonPressed
703 riMATCUTSetPathData               722 riMATCUTSetExecutionPlan
704 riMATCUTProcessingPathData        723 riMATCUTGetExecutionPlan
705 riMATCUTProcessingPathDataComplete 724 riMATCUTUseV1
706 riMATCUTNeedAccessoryChange       725 riMATCUTUseV2
707 riMATCUTAccessoryChanged          726 riMATCUTGettingDevicePressureSettings
710 riMATCUTSetProgress               727 riMATCUTCompleteSuccess
715 riMATCUTReportTool                728 riMATCUTThetaBacklashProgress
716 riMATCUTReportToolAck             729 riMATCUTPerformMakeAgainUnloadForNoMatMaterial
717 riMATCUTAbortCut                  730 riMATCUTUnexpectedMatSizeDetected
718 riMATCUTPresentCarriage
719 riMATCUTSimulateLoadButtonPressed

1200 riOPENDEVICEInteraction          1206 riOPENDEVICEMachineRegistrationNeeded
1202 riOPENDEVICENeedFirmwareValuesSet 1211 riOPENDEVICEEncryptionGetHelloWebRequest
1203 riOPENDEVICEUpdatedFirmwareValues 1212 riOPENDEVICEEncryptionSetHelloWebResponse
1205 riOPENDEVICEFirmwareUpdateNeeded 1213 riOPENDEVICEEncryptionGetWebRequest
                                     1214 riOPENDEVICEEncryptionSetWebResponse
```

Other ranges: 400 PTCC calibration, 500 firmware update, 900 cartridge link,
1300 ZTS (tool theta homing), 1400 parallel offset, 1500 force gauge, 1600 backlash,
1700 force curve, 1800 gear ratio, 1900 discover/pair, 2001 cut diagnostics test,
2100 autotune, 2200 pen-to-blade, 2300 theta bias, 2400 theta offset, 2500 pressure
adjust, 2700 cut-squares pressure, 2800 customer theta, 2900/3001 cleaning,
4001 PTC tests, 5001 PTBC, 6001 CPR.

## Machine error codes

Surfaced as named constants in the app; these are the values `PBAck.errorCode` and
`PBMachineStatus.bridgeError` can hold.

```
XY / XYMOTION (motion)
   6 XY_INVALID_MOTOR_AXIS        53 XYMOTION_FAILED_X_ERROR_LIM    54 XYMOTION_FAILED_Y_ERROR_LIM
   7 XY_INVALID_VEL               55 XYMOTION_FAILED_ENCODER_FAILURE 56 XYMOTION_FAILED_TIMEOUT
   8 XY_INVALID_VEL_JUMP          57 XYMOTION_FAILED_REFERENCE_PROFILE_ERROR
   9 XY_INVALID_ACCEL             58 XYMOTION_FAILED_MAT_NOT_DETECTED
  10 XY_MOTION_IN_PROGRESS_ERROR  84 XYMOTION_FAILED_Z_ERROR_LIM    85 XYMOTION_FAILED_T_ERROR_LIM
  11 XY_MOTION_IN_BUFFER_ERROR   101 XYMOTION_FAILED_MAT_ALIGN
  12 XY_MOTION_TIMEOUT           102..105 XYMOTION_FAILED_{X,Y,Z,T}_WRONG_DIR
  13 XY_MOTION_MOVE_RELATIVE_FAILURE 106..109 XYMOTION_FAILED_{X,Y,Z,T}_NO_MOTION
  14 XY_PATH_FULL                189 XYMOTION_FAILED_MAT_EDGE_NOT_DETECTED
  15 XY_PATH_EMPTY               18 XY_MAT_LOADING_INVALID_TOP_MARGIN
  16 XY_PATH_LOCKOUT             62/63 XY_INTR_OUT_OF_{TOP,BOTTOM}_RANGE
  17 XY_PATH_ERROR               64 XY_PATH_ERROR_DIV_BY_ZERO  65 XY_PATH_SLEW_VEL_ZERO
  188 XY_PATH_SUBSEGMENT_EXCLUDED 191 XY_INVALID_CUT_JERK  192 XY_INVALID_MOVE_JERK
 126 XY_PATH_TIME_MISMATCH_ERROR 127/128 XY_PATH_INVALID_{RAMPED,CONST_VEL}_MOVE_PARAMS
 129/130 XY_PATH_NEGATIVE_{ACCEL,SLEW}_TIME

path planning
 151..159 SPLINE_PATH_*   164..172,196,197 VEL_PLAN_*   160..163 RES_ACC_CON_*
 177..181 PAUSE_*         182 INVALID_INJECT_Z_MOVES    193 INVALID_TARGET_VEL_FOR_MOVETO_DECEL

link / fifo
  33 DRAW_FIFO_FULL       34 DRAW_FIFO_EMPTY            32 DRAW_DEVICE_CUT_PATH_MA
  60 INCOMING_CMD_DROPPED 68 INCOMING_CMD_DROPPED_TIMEOUT 70 UNKNOWN_COMMAND
 125 INCOMING_CMDTYPE_UNRECOGNIZED 230 INCOMING_CMD_UNSUPPORTED_PARAM
  72 UNKNOWN_ENCRYPTION_REQUIREMENT
  77 BT_UART_FRAME_ERROR  79 BT_UART_OVERFLOW  219 BT_UART_RX_TIMEOUT
 236 BT_MODULE_NOT_RESPONDING 237 BT_MODULE_MAC_BT_MISMATCH 238 BT_MODULE_FLOW_CONTROL_ERROR
 194 BT_PARAM_FACTORY_RESET

memory / theta
 118..124 EEPROM_*  38/39/41/42/43 PERSISTENT_*  140..142 INVALID_WRITE_TO_OOB_*
  95 THETA_HOMING_ERROR  97 THETA_HOMING_ERROR_HOME_FEATURE
  99 THETA_HOMING_ERROR_CARRIAGE_POSITION  131 THETA_AUTOTUNE_FAIL
  45/46 SCANTO_SCAN_LENGTH_*  82 SCANTO_INVALID_NUM_EDGES  83 SCANTO_MACHINE_IN_MOTION
```

## Command classes in `CricutDevice`

Length-prefixed C++ names inside the plugin binary.

Athena (Maker family, 28): `AbortCutting` `BluetoothAlert` `CPRToggle` `CalcThetaBacklash`
`ClearError` `GetInterfaceState` `GetMachineStatus` `GetPersistentValueCount` `HomeTheta`
`Move4D` `MoveZ` `NewAES` `ReadErrorSeverity` `ReadPosition4d` `ScanForEdgeFloat`
`SendZeros` `SetFullToolState` `SetMachineState` `SetSpeedState` `SetToolState`
`ToolDetect` (+ `Device`).

Zorro (Explore family, 64): `AbortCutting` `BeginDraw` `BeginScan` `BluetoothUART`
`CartridgeLink` `CartridgeLinkQuery` `CheckFirmware` `ClearButtonState`
`CommitPersistentValue` `CutTestPatternXYScales` `DrawVectorFloat` `EdgeScan`
`EnableZMotors` `EndDraw` `EndScan` `GetCartridgeName` `GetCommMode` `GetCommandCount`
`GetInterfaceState` `GetLastCutCommandCount` `GetMachineStatus` `GetMaterialDial`
`GetPersistentMemory` `HIDErase` `HIDGetStatus` `HIDProgram` `HIDReset` `HIDSetPlatform`
`HomeZAxis` `LoadMat` `MultiDrawVector` `NewAES` `OrientBlade` `Origin` `PaperStatus`
`PowerCycle` `ReadPositionFloat` `RebootHIDMode` `RepeatLastResponse` `ResetAES`
`SendZeros` `SetLEDStates` `SetMachineState` `SetPersistentMemory` `SetSpeed`
`SetZMotorState` `SimulateButtonPress` `UARTBaud` `ZParamRead` (+ `Device`).

`BeginDraw` `EndDraw` `MultiDrawVector` `DrawVectorFloat` `LoadMat` `ClearButtonState`
`SetLEDStates` `SimulateButtonPress` are Zorro-only. The Maker answers them anyway, so the
Athena firmware keeps the Zorro opcodes. The Athena-only ones (`Move4D` `MoveZ`
`SetToolState` `SetFullToolState` `SetSpeedState` `ToolDetect` `HomeTheta`
`CalcThetaBacklash`) are not yet mapped to opcodes in this driver.

## Getting the opcode ↔ name mapping

The bridge logs its own frames as `PBCommandLog{hexBytes, rawBytes, isRequest, size,
details, commandTypeNew}`. Logging is gated by a feature flag the app exposes in its own
dev-tools modal (tab `DevModal-CricutTab-FeatureFlags`):

```
AUTO_UPDATE_ENABLED              Auto Update
FULL_EXECUTABLE_LOGGING          Full Executable Logging
OFFLINE_FALLBACK_ENABLED         Offline Fallback
LOCK_ALL_MACHINES                Lock All Machines
OFFLINE_V1                       Offline (V1)
DH_MAIN_STATSIG_FLAGS_ON         Load Feature Flags From Statsig
USE_NON_ROUTABLE_STARTUP_DIALOGS Use Non-Routable Startup Dialogs
```

`FULL_EXECUTABLE_LOGGING` turns on `_logger.debug` for every message the app sends and
receives. The renderer can also call `CreateLogFile` / `ListLogFiles` / `ReadLogFile` /
`AppendToLogFile` / `DeleteLogFile` / `PromptToSaveToDisk`, and `bridge.log` is one of the
files. `ENABLE_BRIDGE_LOG_FILES` (method action 34) and `GET_COMMAND_LOG_MA` (31) reach the
same data through the bridge.

Procedure: turn on `FULL_EXECUTABLE_LOGGING`, create a log file, run one cut, read the log.
Each frame appears as hex with its `details` name, which pairs opcodes to the names above.

## Not yet resolved

- opcode ↔ command-class mapping (the procedure above produces it).
- `DB_PAUSE 1` vs the wire pause bit `0x10` in `src/opcode.rs`.
- `AthenaMove4D` / `AthenaMoveZ` / `AthenaSetToolState` opcodes and payload layout.
- `PBMatPathData.pathData` string format, and what `pathEncrypted` covers.
