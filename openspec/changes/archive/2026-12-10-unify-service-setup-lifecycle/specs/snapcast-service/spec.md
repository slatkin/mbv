# Spec Delta

## REMOVED Requirements

### Requirement: A cancelled setup keeps the previous worker
**Reason**: The setup forms have no Cancel button, and Esc keeps the typed values, so no user action cancels a setup.
**Migration**: A check that fails keeps the previous setup and worker. The user waits for the bounded check to end.
