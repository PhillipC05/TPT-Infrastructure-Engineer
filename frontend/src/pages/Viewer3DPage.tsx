import { SavedDesigns } from '../components/design/SavedDesigns';

export default function Viewer3DPage() {
  return (
    <SavedDesigns
      title="3D viewer"
      description="Orbit the 3D model of any design saved to a project. Drag to rotate, scroll to zoom."
      defaultTab="3d"
    />
  );
}
