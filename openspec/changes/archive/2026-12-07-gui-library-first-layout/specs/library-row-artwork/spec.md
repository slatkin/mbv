# Spec Delta

## MODIFIED Requirements

### Requirement: The thumb fits the image by its shape

In the Compact list layout and in a list with no List layout, the thumb SHALL keep one fixed landscape box on every top-level row. A landscape image SHALL fill the box. A portrait image SHALL fill the box, cropped. A square image SHALL show whole, with no crop. The shape SHALL come from the image's own pixels once the image is loaded.

#### Scenario: A book cover

- **WHEN** an Audiobooks row's portrait cover loads in the Compact list layout
- **THEN** the cover fills the thumb, cropped

#### Scenario: A podcast cover

- **WHEN** a Podcasts row's square cover loads in the Compact list layout
- **THEN** the whole cover shows in the thumb, with no crop

### Requirement: Row images are fetched at row size

The Client core SHALL fetch a row thumb's image from the Service at a size near the thumb's painted size in the list's List layout, separately from the Hero's image, and SHALL cache it under its own key. An Emby request SHALL carry the image tag that the Service declares for that image when it is known, and the cache key SHALL hold that tag. An Audiobookshelf cover request SHALL ask for a row-sized width, and its cache key SHALL hold the library item's last update time when it is known.

#### Scenario: The server art changes

- **GIVEN** a row's Emby image is cached under its image tag
- **WHEN** the Service declares a new tag for that image
- **THEN** the row's next paint requests the image under the new tag

#### Scenario: A row image is cached on disk

- **GIVEN** a row's image is in the disk cache under its current key
- **WHEN** the row paints again after a restart
- **THEN** the image shows with no Service request

#### Scenario: The Hero image is not reused at full size

- **GIVEN** the Hero image of a row's item is cached
- **WHEN** the row paints and its own row image is not cached
- **THEN** the Client core requests the row-sized image

## ADDED Requirements

### Requirement: Large and tile thumbs take the item's media shape

In the Large list layout and in the Thumbnails layout, the thumb's box SHALL take the item's media shape: a 2:3 portrait box for a video item and a square box for an audio item. The image SHALL fill that box, cropped when its own shape differs.

#### Scenario: A movie tile

- **WHEN** a Movies list paints a movie's tile in the Thumbnails layout
- **THEN** the tile's art box is a 2:3 portrait box filled by the movie's poster

#### Scenario: A podcast in the Large list layout

- **WHEN** a Podcasts list paints an episode row in the Large list layout
- **THEN** the row's thumb is a square box filled by the episode's cover

### Requirement: Each thumb size has its own cache key

Each List layout's thumb size SHALL have its own row image cache key, so a layout change never paints an image fetched for a smaller thumb at a larger size. A thumb whose size-specific image is not cached SHALL show its loading state until that image arrives.

#### Scenario: A layout change fetches the tile size

- **GIVEN** a Movies list's Compact row images are cached
- **WHEN** the user switches the list to the Thumbnails layout
- **THEN** the Client core requests the tile-sized images for the tiles in view, and the tiles show their loading state until those images arrive
