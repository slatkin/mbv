## REMOVED Requirements

### Requirement: mbvd connect installs a Service locally

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: mbvd connect is an interactive exclusive action

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Connect diagnostics do not disclose Service credentials

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Candidate setup validates before commit

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Repair and replacement use the same command

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Running owner reconciles from persisted state

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Different-server replacement clears owner state before activation

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: mbvd connect installs Audiobookshelf locally

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Audiobookshelf connect validates before commit

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Audiobookshelf connect repair and replacement use the same command

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: mbvd disconnect abs removes Audiobookshelf without confirmation

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Audiobookshelf administration reconciles a running owner

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: mbvd connect installs Subsonic locally

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: mbvd disconnect removes Subsonic without confirmation

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

### Requirement: Subsonic administration reconciles a running owner

**Reason**: Packaged `mbvd` has no Service setup of its own. It takes every Service credential from its queue (`packaged-queue-credentials`), so `mbvd --connect`, `mbvd --disconnect`, and their reconciliation no longer exist.

**Migration**: Connect the Service in the GUI and play to `mbvd`; the GUI sends the credential with the queue. Service secret files that an earlier `mbvd --connect` wrote are ignored and can be deleted by hand.

